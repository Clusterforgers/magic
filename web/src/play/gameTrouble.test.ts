// Goal: whatever goes wrong between the page and its game, the player ends with the game as the server holds it: a question whose answer was not used is asked again, a refused resync is asked again, undone lines leave the log also when they were undone while the page was away, lines marked done stay done, an account loaded late brings its own stops, and a seat that is out hears nothing of the settings its page sent by itself.
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { EventView, Stop } from '@/protocol/generated'
import { batchOf, must } from '@/test-utils/batches'
import { pass, priorityDecision, startSession } from '@/test-utils/harness'
import { lateJoin } from '@/test-utils/transcripts'
import { welcome } from '@/test-utils/socketSetup'
import { attachAccount, flowPrefs, resetFlowPrefs } from './flowPrefs'

const snapshot = must(
  lateJoin.messages.find((message) => message.type === 'Snapshot'),
  'snapshot',
)
const base = snapshot.state
const passed = (player: number): EventView => ({ Public: { PriorityPassed: { player } } })
const events = (from_seq: number, list: EventView[]) => ({
  type: 'Events',
  ...batchOf(base, { from_seq, events: list }),
})
const refusal = (code: string, message = 'detail') => ({ type: 'Error', code, message })

function playing() {
  const h = startSession()
  h.join()
  h.deliver(snapshot)
  return h
}

afterEach(() => {
  attachAccount(flowPrefs(), () => {})
  resetFlowPrefs()
  window.localStorage.clear()
})

describe('an answer the server could not use', () => {
  it.each(['Internal', 'StaleDecision', 'IllegalAnswer'])('%s brings the question back', (code) => {
    const h = playing()
    h.deliver(priorityDecision(7))
    expect(h.session.answer(pass)).toBe(true)
    h.deliver(refusal(code))
    expect(h.sentOf('Resync')).toHaveLength(1)
    h.deliver(snapshot, priorityDecision(7))
    expect(h.state().pending).toMatchObject({ id: 7 })
  })

  it('an Internal with nothing in flight asks for nothing', () => {
    const h = playing()
    h.deliver(priorityDecision(7), refusal('Internal'), refusal('Internal'))
    expect(h.sentOf('Resync')).toEqual([])
    expect(h.state().pending).toMatchObject({ id: 7 })
  })

  it('an Internal answers the manual action that caused it', () => {
    const h = playing()
    const reply = vi.fn()
    h.session.manual({ Tap: { object: 3 } }, reply)
    h.deliver(refusal('Internal'))
    expect(reply).toHaveBeenCalledWith(expect.objectContaining({ ok: false }))
    expect(h.sentOf('Resync')).toEqual([])
  })
})

describe('a resync the busy table refused', () => {
  it('is asked again, and the table goes on from its snapshot', () => {
    const h = playing()
    h.deliver(events(snapshot.seq + 5, [passed(0)]))
    expect(h.sentOf('Resync')).toHaveLength(1)
    h.deliver(refusal('Unfinished', 'The table is still busy.'))
    h.timers.advance(5_000)
    expect(h.sentOf('Resync')).toHaveLength(2)
    h.deliver({ ...snapshot, seq: snapshot.seq + 6 }, priorityDecision(9))
    h.deliver(events(snapshot.seq + 6, [passed(1)]))
    expect(h.state()).toMatchObject({ seq: snapshot.seq + 7, pending: { id: 9 } })
  })

  it('is not asked again once the connection is gone', () => {
    const h = playing()
    h.deliver(events(snapshot.seq + 5, [passed(0)]), refusal('Unfinished'))
    h.session.disconnect()
    h.timers.advance(5_000)
    expect(h.sentOf('Resync')).toHaveLength(1)
  })
})

describe('the log after a reconnect', () => {
  it('drops the lines that were undone while the page was away', () => {
    const h = playing()
    h.deliver(events(snapshot.seq, [passed(0), passed(1), passed(2)]))
    const first = h.state().log[0]
    h.net.last.fail()
    h.timers.advance(250)
    h.open()
    const now = [passed(0), passed(5), passed(6), passed(7)]
    h.deliver(welcome, { ...snapshot, seq: snapshot.seq + 4, log: now })
    expect(h.state().log.map((entry) => entry.event)).toEqual(now)
    // What still holds keeps what only the page knows of it.
    expect(h.state().log[0]).toBe(first)
  })
})

describe('lines to do by hand', () => {
  const due = (text: string): EventView => ({
    Public: { ByHandDue: { source: { id: 999_999, counter: 0 }, controller: 0, text } },
  })
  const texts = (h: ReturnType<typeof playing>) => h.state().dueLines.map((line) => line.text)

  it.each([false, true])('stay done when a snapshot tells of them again (rewound: %s)', (rewound) => {
    const h = playing()
    h.deliver(events(snapshot.seq, [due('Draw a card.')]))
    expect(texts(h)).toEqual(['Draw a card.'])
    h.session.clearDueLines()
    h.deliver({ ...snapshot, seq: snapshot.seq + 1, log: [due('Draw a card.')], rewound })
    expect(texts(h)).toEqual([])
  })

  it.each([false, true])('show once while they wait (rewound: %s)', (rewound) => {
    const h = playing()
    h.deliver(events(snapshot.seq, [due('Draw a card.')]))
    h.deliver({ ...snapshot, seq: snapshot.seq + 1, log: [due('Draw a card.')], rewound })
    expect(texts(h)).toEqual(['Draw a card.'])
  })

  it('leave with the move that is taken back', () => {
    const h = playing()
    h.deliver(events(snapshot.seq, [passed(1), due('Draw a card.')]))
    h.deliver({ ...snapshot, seq: snapshot.seq + 1, log: [passed(1)], rewound: true })
    expect(texts(h)).toEqual([])
  })

  it('come with a snapshot that brings them, on a reload and after a gap', () => {
    const reloaded = startSession()
    reloaded.join()
    reloaded.deliver({ ...snapshot, log: [due('Scry 1.')] })
    expect(texts(reloaded)).toEqual(['Scry 1.'])
    const h = playing()
    h.deliver({ ...snapshot, seq: snapshot.seq + 2, log: [passed(1), due('Scry 1.')] })
    expect(texts(h)).toEqual(['Scry 1.'])
  })
})

describe('an account loaded after the Welcome', () => {
  const stop = (step: Stop['step']): Stop => ({ side: 'Own', step, keep: true })
  const load = (defaultStops: Stop[]) => attachAccount({ ...flowPrefs(), defaultStops }, () => {})

  it('gives a first game its own stops in place of the browser defaults', () => {
    const h = startSession()
    h.join()
    const given = flowPrefs().defaultStops
    const from = h.sent().length
    load([stop('Upkeep')])
    expect(h.sent().slice(from)).toEqual([
      ...given.map(({ side, step }) => ({ type: 'SetStop', side, step, on: false, keep: true })),
      { type: 'SetStop', side: 'Own', step: 'Upkeep', on: true, keep: true },
    ])
  })

  it('leaves the stops the player chose meanwhile, and those of a game joined before', () => {
    const chosen = startSession()
    chosen.join()
    chosen.deliver({ type: 'Stops', stops: [stop('Draw')] })
    const from = chosen.sent().length
    load([stop('Upkeep')])
    expect(chosen.sent().slice(from)).toEqual([])
    const again = startSession()
    again.join()
    load([stop('End')])
    expect(again.sentOf('SetStop')).toEqual([])
  })
})

describe('a lesson', () => {
  it.each([true, false])(
    'keeps the yields of its game out of the account (saved prefs: %s)',
    (savedPrefs) => {
      const h = startSession({ savedPrefs })
      h.join()
      h.deliver({ type: 'AutoYields', yields: [{ name: 'Bear', text: 'Growl.' }] })
      expect(flowPrefs().autoYields).toHaveLength(savedPrefs ? 1 : 0)
    },
  )
})

describe('the settings a page sends by itself', () => {
  it.each([
    ['in the game', null, false],
    ['out of it', 'Conceded', true],
  ] as const)('and the server refuses are told by whether the seat is %s', (_, lost, quiet) => {
    const h = startSession()
    h.join()
    const sent = h.sentOf('SetStop').length
    expect(sent).toBeGreaterThan(0)
    const players = base.players.map((player) =>
      player.seat === h.state().seat ? { ...player, lost } : player,
    )
    h.deliver({ ...snapshot, state: { ...base, players } })
    for (let refused = 0; refused < sent; refused += 1) h.deliver(refusal('BadMessage'))
    expect(h.state().notice === null).toBe(quiet)
    // What the player asks for afterwards is answered as ever.
    h.deliver(refusal('BadMessage'))
    expect(h.state().notice).not.toBeNull()
  })
})
