// Goal: the event log and the chat keep only their newest lines, in order and with the server's positions, a rewound Snapshot replaces the log from its first position on, and chat input is trimmed and bounded the way the server bounds it.
import { chatLine } from '@/test-utils/chat'
import { describe, expect, it } from 'vitest'
import type { EventView } from '@/protocol/generated'
import { batchOf, must } from '@/test-utils/batches'
import { startSession } from '@/test-utils/harness'
import { lateJoin } from '@/test-utils/transcripts'
import { LOG_LIMIT } from './store'
import { CHAT_LIMIT } from './talk'
import { MAX_CHAT_CHARS } from './talk'

const snapshot = must(
  lateJoin.messages.find((message) => message.type === 'Snapshot'),
  'snapshot',
)
const base = snapshot.state

/** `count` distinct events, numbered by the seat they name so a test can tell them apart. */
const events = (from: number, count: number): EventView[] =>
  Array.from({ length: count }, (_, i): EventView => ({ Public: { PriorityPassed: { player: from + i } } }))

/** The batch message that continues the log at `fromSeq`, leaving the table as the snapshot had it. */
const batch = (fromSeq: number, count: number) => ({
  type: 'Events',
  ...batchOf(base, { from_seq: fromSeq, events: events(fromSeq, count) }),
})

function started() {
  const h = startSession()
  h.join()
  h.deliver(snapshot)
  return h
}

describe('the event log', () => {
  it('starts empty at a Snapshot and fills with positions that follow the snapshot', () => {
    const h = started()
    expect(h.state().log).toEqual([])
    h.deliver(batch(snapshot.seq, 3))
    expect(h.state().log.map((entry) => entry.seq)).toEqual([
      snapshot.seq,
      snapshot.seq + 1,
      snapshot.seq + 2,
    ])
    expect(h.state().log.map((entry) => entry.event)).toEqual(events(snapshot.seq, 3))
    expect(h.state().seq).toBe(snapshot.seq + 3)
  })

  it.each([
    ['one batch of 1200', [1200]],
    ['two batches of 300', [300, 300]],
    ['seven batches of 100', [100, 100, 100, 100, 100, 100, 100]],
    ['exactly the limit', [LOG_LIMIT]],
    ['one over the limit', [LOG_LIMIT + 1]],
  ])('keeps the newest %s events only, oldest dropped, positions unbroken', (_name, sizes) => {
    const h = started()
    let at = snapshot.seq
    for (const size of sizes) {
      h.deliver(batch(at, size))
      at += size
    }
    const log = h.state().log
    const total = at - snapshot.seq
    expect(log).toHaveLength(Math.min(LOG_LIMIT, total))
    expect(log.at(-1)?.seq).toBe(at - 1)
    expect(log[0]?.seq).toBe(at - log.length)
    expect(log.map((entry) => entry.seq)).toEqual(log.map((_entry, i) => at - log.length + i))
    expect(log.map((entry) => entry.event)).toEqual(events(at - log.length, log.length))
  })

  it('keeps the entries of earlier batches by identity while it grows', () => {
    const h = started()
    h.deliver(batch(snapshot.seq, 2))
    const first = h.state().log
    h.deliver(batch(snapshot.seq + 2, 2))
    expect(
      h
        .state()
        .log.slice(0, 2)
        .every((entry, i) => entry === first[i]),
    ).toBe(true)
  })

  it('leaves the log alone for a batch with no events', () => {
    const h = started()
    h.deliver(batch(snapshot.seq, 2))
    const before = h.state().log
    h.deliver(batch(snapshot.seq + 2, 0))
    expect(h.state().log).toBe(before)
  })

  it('keeps its history across a Snapshot that continues it, and drops what the Snapshot makes untrue', () => {
    const h = started()
    h.deliver(batch(snapshot.seq, 10))
    h.deliver({ type: 'Snapshot', seq: snapshot.seq + 10, state: base })
    expect(h.state().log).toHaveLength(10)
    h.deliver({ type: 'Snapshot', seq: snapshot.seq + 4, state: base })
    expect(h.state().log.map((entry) => entry.seq)).toEqual([0, 1, 2, 3].map((i) => snapshot.seq + i))
    h.deliver({ type: 'Snapshot', seq: 0, state: base })
    expect(h.state().log).toEqual([])
  })
})

describe('the log a Snapshot brings', () => {
  /** A page that joined a game at `seq` and was sent `count` events of history with it, or one whose log holds `held`. */
  function joined(seq: number, count: number, held = 0) {
    const h = startSession()
    h.join()
    h.deliver(snapshot)
    if (held > 0) h.deliver(batch(snapshot.seq, held))
    h.deliver({ type: 'Snapshot', seq, state: base, log: events(100, count) })
    return h
  }
  const seqs = (h: ReturnType<typeof startSession>) => h.state().log.map((entry) => entry.seq)
  const range = (from: number, to: number) => Array.from({ length: to - from }, (_, i) => from + i)

  it.each([
    ['a reload, with its history', 40, 5, 0, range(35, 40)],
    ['a reload at the start of a game, without any', 7, 0, 0, []],
    ['a reload, with more history than the game has events', 3, 5, 0, []],
    [
      'a page that holds the newest events only',
      snapshot.seq + 10,
      10,
      3,
      range(snapshot.seq, snapshot.seq + 10),
    ],
    ['a page that holds the history already', snapshot.seq + 4, 4, 4, range(snapshot.seq, snapshot.seq + 4)],
    [
      'a gap: the page keeps what it had before it',
      snapshot.seq + 30,
      5,
      3,
      [...range(snapshot.seq, snapshot.seq + 3), ...range(snapshot.seq + 25, snapshot.seq + 30)],
    ],
  ])('%s', (_name, seq, count, held, expected) => {
    expect(seqs(joined(seq, count, held))).toEqual(expected)
  })

  it('reads the history at the positions the server counts, oldest first', () => {
    const h = joined(40, 5)
    expect(h.state().log.map((entry) => entry.event)).toEqual(events(100, 5))
    expect(h.state().seq).toBe(40)
  })

  it('keeps the events a page holds as they are, since they know names the history cannot', () => {
    const h = startSession()
    h.join()
    h.deliver(snapshot)
    h.deliver(batch(snapshot.seq, 4))
    const held = h.state().log
    h.deliver({ type: 'Snapshot', seq: snapshot.seq + 4, state: base, log: events(snapshot.seq - 2, 6) })
    expect(h.state().log.slice(-4)).toEqual(held)
    expect(
      h
        .state()
        .log.slice(-4)
        .every((entry, i) => entry === held[i]),
    ).toBe(true)
  })

  it('keeps only the newest LOG_LIMIT events', () => {
    const h = startSession()
    h.join()
    h.deliver({ type: 'Snapshot', seq: 2000, state: base, log: events(0, LOG_LIMIT + 100) })
    expect(h.state().log).toHaveLength(LOG_LIMIT)
    expect(h.state().log.at(-1)?.seq).toBe(1999)
  })

  it('counts the snapshots it applied', () => {
    const h = joined(40, 5)
    expect(h.state().snapshots).toBe(2)
  })
})

describe('a rewound Snapshot', () => {
  /** A page that holds `held` events from the snapshot on, then is sent a rewound Snapshot at `seq` with `count` events. */
  function rewound(held: number, seq: number, count: number) {
    const h = started()
    h.deliver(batch(snapshot.seq, held))
    const snapshots = h.state().snapshots
    h.deliver({ type: 'Snapshot', seq, state: base, log: events(500, count), rewound: true })
    return { h, snapshots }
  }

  it.each([
    ['a cut in the middle of what the page holds', 10, 6, 3],
    ['a cut that keeps nothing the page held', 6, 0, 2],
    ['a cut with a history longer than the cut', 8, 5, 5],
  ])(
    '%s: drops the held events from the first position on and takes the history',
    (_name, held, cut, count) => {
      const seq = snapshot.seq + cut
      const { h } = rewound(held, seq, count)
      const start = seq - count
      const log = h.state().log
      expect(log.filter((entry) => entry.seq >= start).map((entry) => entry.event)).toEqual(
        events(500, count),
      )
      const kept = Array.from({ length: Math.max(0, start - snapshot.seq) }, (_, i) => snapshot.seq + i)
      const taken = Array.from({ length: count }, (_, i) => start + i)
      expect(log.map((entry) => entry.seq)).toEqual([...kept, ...taken])
      expect(h.state().seq).toBe(seq)
    },
  )

  it('replaces an event the page holds at a position where the history has another, as an ordinary Snapshot does', () => {
    const plain = started()
    plain.deliver(batch(snapshot.seq, 4))
    plain.deliver({ type: 'Snapshot', seq: snapshot.seq + 4, state: base, log: events(500, 2) })
    expect(
      plain
        .state()
        .log.slice(-2)
        .map((entry) => entry.event),
    ).toEqual(events(500, 2))
    const { h } = rewound(4, snapshot.seq + 4, 2)
    expect(
      h
        .state()
        .log.slice(-2)
        .map((entry) => entry.event),
    ).toEqual(events(500, 2))
    expect(h.state().log).toHaveLength(4)
  })

  it('counts as a snapshot, so the jump does not animate', () => {
    const { h, snapshots } = rewound(5, snapshot.seq + 3, 1)
    expect(h.state().snapshots).toBe(snapshots + 1)
  })
})

describe('incoming chat', () => {
  it('keeps the lines in the order they came, with who said them', () => {
    const h = startSession()
    h.join()
    h.deliver(chatLine(1, 'hi'), chatLine(0, 'hello'))
    expect(h.state().chat).toMatchObject([
      { from: 1, text: 'hi', by: { who: { Seat: 1 } } },
      { from: 0, text: 'hello', by: { who: { Seat: 0 } } },
    ])
  })

  it('keeps only the newest lines', () => {
    const h = startSession()
    h.join()
    for (let n = 0; n < CHAT_LIMIT + 50; n += 1) h.deliver(chatLine(n % 2, `line ${n}`))
    const chat = h.state().chat
    expect(chat).toHaveLength(CHAT_LIMIT)
    expect(chat[0]?.text).toBe('line 50')
    expect(chat.at(-1)?.text).toBe(`line ${CHAT_LIMIT + 49}`)
  })
})

describe('outgoing chat', () => {
  const sendable: [string, string, string][] = [
    ['plain text', 'good game', 'good game'],
    ['padded text', '  good game \n', 'good game'],
    ['text with inner spaces', 'a  b', 'a  b'],
    ['exactly the longest line', 'a'.repeat(MAX_CHAT_CHARS), 'a'.repeat(MAX_CHAT_CHARS)],
    [
      'the longest line of emoji, which are two UTF-16 units each',
      '😀'.repeat(MAX_CHAT_CHARS),
      '😀'.repeat(MAX_CHAT_CHARS),
    ],
  ]

  it.each(sendable)('sends %s', (_name, text, sent) => {
    const h = startSession()
    h.join()
    expect(h.session.chat(text)).toBe(true)
    expect(h.sentOf('Chat')).toEqual([{ type: 'Chat', text: sent }])
    expect(h.state().notice).toBeNull()
  })

  it.each([
    ['nothing', ''],
    ['spaces', '   '],
    ['whitespace of every kind', ' \t\n\r '],
  ])('does not send %s', (_name, text) => {
    const h = startSession()
    h.join()
    expect(h.session.chat(text)).toBe(false)
    expect(h.sentOf('Chat')).toEqual([])
    expect(h.state().notice).toBeNull()
  })

  it.each([
    ['one character too many', 'a'.repeat(MAX_CHAT_CHARS + 1)],
    ['one emoji too many', '😀'.repeat(MAX_CHAT_CHARS + 1)],
  ])('refuses %s in the chat itself instead of letting the server refuse it', (_name, text) => {
    const h = startSession()
    h.join()
    expect(h.session.chat(text)).toBe(false)
    expect(h.sentOf('Chat')).toEqual([])
    expect(h.state().chatRefused?.reason).toBe('TooLong')
    expect(h.state().notice).toBeNull()
  })
})
