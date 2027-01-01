// Goal: every frame the server could send becomes a typed message or a typed FrameError; nothing malformed throws or slips through.
import { describe, expect, it } from 'vitest'
import { withWholeObjects } from '@/net/alike'
import { isRecord } from '@/net/check'
import { KINDS } from '@/test-utils/decisions'
import { lateJoin, transcripts } from '@/test-utils/transcripts'
import { MAX_FRAME_CHARS, parseFrame, parseMessage } from './parse'

const wire = (value: unknown): string => JSON.stringify(value)

/** A recorded message with the objects alike of its batch or its view written out, as the page holds it. */
function whole(item: unknown): unknown {
  const message = withWholeObjects(item)
  return isRecord(message) && message.type === 'Snapshot'
    ? { ...message, state: withWholeObjects(message.state) }
    : message
}

/** A copy of `node` with the value at `path` replaced; `undefined` removes the field on the wire. */
function put(node: unknown, path: readonly (string | number)[], value: unknown): unknown {
  const [head, ...rest] = path
  if (head === undefined) return value
  if (Array.isArray(node)) {
    const copy: unknown[] = [...node]
    copy[Number(head)] = put(node[Number(head)], rest, value)
    return copy
  }
  if (isRecord(node)) return { ...node, [head]: put(node[head], rest, value) }
  throw new Error(`no field ${String(head)} to replace`)
}

const first = (type: string): Record<string, unknown> => {
  const found = lateJoin.raw.find((item) => isRecord(item) && item.type === type)
  const message = whole(found)
  if (!isRecord(message)) throw new Error(`the fixture has no ${type}`)
  return message
}

const withObjects = lateJoin.raw.find(
  (item) =>
    isRecord(item) && item.type === 'Events' && Array.isArray(item.objects) && item.objects.length > 0,
)

/** Every step of a turn, as the server names them. */
const STEPS = [
  'Untap',
  'Upkeep',
  'Draw',
  'Main1',
  'BeginCombat',
  'DeclareAttackers',
  'DeclareBlockers',
  'FirstStrikeDamage',
  'CombatDamage',
  'EndCombat',
  'Main2',
  'End',
  'Cleanup',
]
const SIDES = ['Own', 'Opponent']
const MODES = ['Off', 'NextWindow', 'Held']
// Lasting and one-turn stops alternate, so both kinds are on every side.
const everyStop = SIDES.flatMap((side) => STEPS.map((step, n) => ({ side, step, keep: n % 2 === 0 })))

/** One valid sample of every server message type. */
const samples: Record<string, Record<string, unknown>> = {
  // The recorded welcome holds no stops; this one holds two, so the checks reach into the list.
  Welcome: {
    ...first('Welcome'),
    stops: [
      { side: 'Own', step: 'Main1', keep: true },
      { side: 'Opponent', step: 'End', keep: false },
    ],
    full_control: 'Held',
  },
  Snapshot: first('Snapshot'),
  Events: isRecord(withObjects) ? withObjects : first('Events'),
  Decision: first('Decision'),
  GameOver: first('GameOver'),
  Lobby: {
    type: 'Lobby',
    seats: [
      { seat: 0, name: 'Ana', connected: true, ready: false },
      { seat: 1, name: 'Bo', connected: false, ready: true },
    ],
    needed: 1,
  },
  Chat: { type: 'Chat', line: 7, from: 1, by: { who: { Seat: 1 }, name: 'Bo' }, text: 'good luck' },
  ChatRoom: {
    type: 'ChatRoom',
    gif_key: 'key',
    lines: [],
    you: 0,
  },
  ChatReacted: {
    type: 'ChatReacted',
    line: 7,
    reactions: [{ emoji: '👍', by: [{ who: { Seat: 1 }, name: 'Bo' }] }],
  },
  TableReacted: { type: 'TableReacted', emoji: '😮', by: { who: { Watcher: 0 }, name: 'Cy' }, about: 12 },
  ChatRefused: { type: 'ChatRefused', reason: { TooManyLines: { wait_ms: 900 } } },
  Error: { type: 'Error', code: 'StaleDecision', message: 'that decision is not pending for you' },
  Yielding: { type: 'Yielding', until: 'EndOfTurn' },
  Stops: {
    type: 'Stops',
    stops: [
      { side: 'Own', step: 'Upkeep', keep: false },
      { side: 'Opponent', step: 'DeclareBlockers', keep: true },
    ],
  },
  FullControl: { type: 'FullControl', mode: 'NextWindow' },
  AutoChoices: {
    type: 'AutoChoices',
    choices: { order_triggers: true, assign_damage: false, smart_stops: false },
  },
  AutoYields: {
    type: 'AutoYields',
    yields: [{ name: 'Soul Warden', text: 'Whenever another creature enters, you gain 1 life.' }],
  },
  Bank: { type: 'Bank', seat: 1, bank: 2 },
  Presence: { type: 'Presence', seat: 1, connected: false },
  Working: { type: 'Working', stage: 'Started' },
  Deciding: { type: 'Deciding', seats: [{ seat: 1, kind: 'ChooseTargets' }] },
  Spectators: {
    type: 'Spectators',
    count: 3,
    watchers: [{ name: 'Gina', side: 1 }, { name: 'Hal' }, { name: 'Ana', table_only: true }],
  },
  Watching: { type: 'Watching', side: 1 },
  HandHidden: { type: 'HandHidden', on: true },
  Withdrawn: { type: 'Withdrawn', decision: 7, played: true },
  PassHeld: { type: 'PassHeld', held: true },
  DecksRevealed: { type: 'DecksRevealed', decks: [{ seat: 1, name: 'Adaptive Enchantment' }] },
  DeckPictures: {
    type: 'DeckPictures',
    cards: [
      { identity: { oracle_id: 'o1', printing_id: 'p1' }, faces: 2 },
      { identity: { oracle_id: 'o2' }, faces: 1 },
    ],
  },
  CardsSeen: {
    type: 'CardsSeen',
    cards: [
      { seat: 1, name: 'Forest', identity: { oracle_id: 'o1' }, count: 3 },
      { seat: 0, name: 'Shock', count: 0 },
    ],
  },
  EndedByAdmin: { type: 'EndedByAdmin' },
  TakeBackOffer: { type: 'TakeBackOffer', offer: { player: 0, kind: 'Cast', name: 'Shock', at: 12 } },
  TakeBackAsked: {
    type: 'TakeBackAsked',
    offer: { player: 0, kind: 'Land', name: 'Forest', at: 9 },
    waiting: [1, 2],
    deadline_ms: 15_000,
  },
  TakeBackEnded: {
    type: 'TakeBackEnded',
    offer: { player: 1, kind: 'Activation', name: 'Prodigal Sorcerer', at: 30 },
    outcome: { type: 'Declined', by: 0 },
  },
  TakeBackRefused: { type: 'TakeBackRefused', reason: 'CardDrawn' },
}

describe('parseFrame on real traffic', () => {
  it.each(transcripts)(
    '$name: every recorded message is accepted and unchanged but for its objects alike, which are whole',
    ({ raw }) => {
      for (const item of raw) {
        const frame = parseFrame(wire(item))
        expect(frame.ok && frame.message).toEqual(whole(item))
      }
    },
  )

  it.each(Object.entries(samples))('%s: unknown extra fields are tolerated', (_type, sample) => {
    expect(parseFrame(wire({ ...sample, added_later: { anything: [1, 2] } })).ok).toBe(true)
  })
})

describe('parseFrame refuses what is not a message', () => {
  const unparsable: [string, unknown, string][] = [
    ['a binary frame', new ArrayBuffer(8), 'not_text'],
    ['a blob', new Blob(['{}']), 'not_text'],
    ['nothing', undefined, 'not_text'],
    ['null', null, 'not_text'],
    ['a number', 42, 'not_text'],
    ['an already decoded object', { type: 'Welcome' }, 'not_text'],
    ['an empty string', '', 'not_json'],
    ['a half object', '{"type":"Welcome"', 'not_json'],
    ['a trailing comma', '{"type":"Chat",}', 'not_json'],
    ['plain words', 'hello there', 'not_json'],
    ['undefined spelled out', 'undefined', 'not_json'],
    ['endless nesting', '['.repeat(50_000), 'not_json'],
    ['null as JSON', 'null', 'bad_shape'],
    ['a number as JSON', '42', 'bad_shape'],
    ['a string as JSON', '"Welcome"', 'bad_shape'],
    ['an array of messages', '[{"type":"Chat","from":0,"text":"x"}]', 'bad_shape'],
    ['an object without a type', '{}', 'bad_shape'],
    ['a numeric type', '{"type":7}', 'bad_shape'],
    ['a null type', '{"type":null}', 'bad_shape'],
    ['an unknown type', '{"type":"Hello"}', 'unknown_type'],
    ['a type in the wrong case', '{"type":"welcome"}', 'unknown_type'],
    ['a client message type', '{"type":"Join","protocol_version":1,"game":"g","name":"n"}', 'unknown_type'],
    ['an inherited property name', '{"type":"toString"}', 'unknown_type'],
    ['a prototype name', '{"type":"__proto__"}', 'unknown_type'],
  ]

  it.each(unparsable)('%s becomes a %s error, not an exception', (_name, data, kind) => {
    expect(parseFrame(data)).toEqual({ ok: false, error: { kind, detail: expect.any(String) } })
  })

  it('drops a frame over the size limit without reading it, and accepts one exactly at the limit', () => {
    const head = '{"type":"Chat","line":1,"from":0,"by":{"who":{"Seat":0},"name":"A"},"text":"'
    const padded = (length: number): string => `${head}${'a'.repeat(length - head.length - 2)}"}`
    expect(parseFrame(padded(MAX_FRAME_CHARS)).ok).toBe(true)
    expect(parseFrame(padded(MAX_FRAME_CHARS + 1))).toMatchObject({ ok: false, error: { kind: 'too_large' } })
    expect(parseFrame('x'.repeat(MAX_FRAME_CHARS * 2))).toMatchObject({
      ok: false,
      error: { kind: 'too_large' },
    })
  })

  it('keeps an echoed unknown type short', () => {
    const frame = parseFrame(wire({ type: 'A'.repeat(5000) }))
    expect(!frame.ok && frame.error.detail.length).toBeLessThan(120)
  })
})

/** Fields an older server leaves out, which read as their default. */
const MAY_BE_MISSING = new Set([
  'Watching.side',
  'Welcome.end_turn_by_hand',
  'Welcome.auto_choices',
  'Welcome.auto_yields',
  'ChatRoom.you',
  'ChatRoom.gif_key',
  'TableReacted.about',
  'Welcome.auto_skips',
])

describe('parseFrame checks the fields of each message', () => {
  const missing = Object.entries(samples).flatMap(([type, sample]) =>
    Object.keys(sample)
      .filter((key) => key !== 'type' && !MAY_BE_MISSING.has(`${type}.${key}`))
      .map((key): [string, string] => [type, key]),
  )

  it('reads a Welcome without "end_turn_by_hand" (an older server) as off, and refuses one that is not a flag', () => {
    const frame = parseFrame(wire(put(samples.Welcome, ['end_turn_by_hand'], undefined)))
    expect(frame.ok && frame.message).toMatchObject({ type: 'Welcome', end_turn_by_hand: false })
    const bad = parseFrame(wire(put(samples.Welcome, ['end_turn_by_hand'], 'on')))
    expect(bad).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
  })

  it.each([
    ['Welcome', ['auto_choices']],
    ['AutoChoices', ['choices']],
  ] as const)(
    'reads a %s without "smart_stops" (an older server) as off, and refuses one that is not a flag',
    (type, at) => {
      const older = { order_triggers: true, assign_damage: false }
      const frame = parseFrame(wire(put(samples[type], [...at], older)))
      expect(frame.ok && frame.message).toMatchObject({ [at[0]]: { ...older, smart_stops: false } })
      const bad = parseFrame(wire(put(samples[type], [...at], { ...older, smart_stops: 'on' })))
      expect(bad).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
    },
  )

  it.each([[{ order_triggers: 'on', assign_damage: false }], [{ order_triggers: true }], [null]])(
    'refuses a Welcome whose "auto_choices" is %o',
    (choices) => {
      expect(parseFrame(wire(put(samples.Welcome, ['auto_choices'], choices)))).toMatchObject({
        ok: false,
        error: { kind: 'bad_shape' },
      })
    },
  )

  it('reads a Welcome without "auto_choices" (an older server) as every decision asked', () => {
    const frame = parseFrame(wire(put(samples.Welcome, ['auto_choices'], undefined)))
    expect(frame.ok && frame.message).toMatchObject({
      type: 'Welcome',
      auto_choices: { order_triggers: false, assign_damage: false, smart_stops: false },
    })
  })

  it('reads a Welcome without "auto_yields" (an older server) as no ability yielded to', () => {
    const frame = parseFrame(wire(put(samples.Welcome, ['auto_yields'], undefined)))
    expect(frame.ok && frame.message).toMatchObject({ type: 'Welcome', auto_yields: [] })
  })

  it.each([
    ['Welcome', 'auto_yields', [{ name: 'Soul Warden' }]],
    ['Welcome', 'auto_yields', 'Soul Warden'],
    ['AutoYields', 'yields', [{ name: 'Soul Warden', text: 3 }]],
    ['AutoYields', 'yields', null],
  ])('refuses a %s whose "%s" is %o', (type, key, value) => {
    expect(parseFrame(wire(put(samples[type], [key], value)))).toMatchObject({
      ok: false,
      error: { kind: 'bad_shape' },
    })
  })

  it.each(missing)('%s without "%s" is a bad_shape that names the field', (type, key) => {
    const frame = parseFrame(wire(put(samples[type], [key], undefined)))
    expect(frame).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
    expect(!frame.ok && frame.error.detail).toContain(`${type}: "${key}"`)
  })

  const wrongTypes: [string, string, string[], unknown][] = [
    ['Welcome', 'protocol_version as text', ['protocol_version'], '1'],
    ['Welcome', 'game as a number', ['game'], 7],
    ['Welcome', 'player as a fraction', ['player'], 0.5],
    ['Welcome', 'player as negative', ['player'], -1],
    ['Welcome', 'seats as null', ['seats'], null],
    ['Welcome', 'auto_pass as text', ['auto_pass'], 'on'],
    ['Welcome', 'auto_pass as a number', ['auto_pass'], 1],
    ['Welcome', 'auto_pass as null', ['auto_pass'], null],
    ['Lobby', 'seats as null', ['seats'], null],
    ['Lobby', 'seats as an object', ['seats'], {}],
    ['Lobby', 'a seat that is text', ['seats', '0'], 'Ana'],
    ['Lobby', 'a seat that is null', ['seats', '1'], null],
    ['Lobby', 'a seat number as text', ['seats', '0', 'seat'], '0'],
    ['Lobby', 'a seat number as a fraction', ['seats', '0', 'seat'], 0.5],
    ['Lobby', 'a seat number out of order', ['seats', '1', 'seat'], 5],
    ['Lobby', 'a seat number repeated', ['seats', '1', 'seat'], 0],
    ['Lobby', 'a name as a number', ['seats', '0', 'name'], 5],
    ['Lobby', 'a name as null', ['seats', '0', 'name'], null],
    ['Lobby', 'connected as text', ['seats', '0', 'connected'], 'yes'],
    ['Lobby', 'connected as a number', ['seats', '0', 'connected'], 1],
    ['Lobby', 'ready as null', ['seats', '0', 'ready'], null],
    ['Lobby', 'ready as text', ['seats', '1', 'ready'], 'true'],
    ['Lobby', 'needed as text', ['needed'], '1'],
    ['Lobby', 'needed as negative', ['needed'], -1],
    ['Lobby', 'needed as a fraction', ['needed'], 0.5],
    ['Lobby', 'needed as null', ['needed'], null],
    ['Lobby', 'teams as null', ['teams'], null],
    ['Lobby', 'teams of an unknown mode', ['teams'], { mode: 'pairs', seats: [0, 1] }],
    ['Lobby', 'teams with a team as text', ['teams'], { mode: 'teams', seats: [0, '1'] }],
    ['Lobby', 'teams for fewer seats than the roster', ['teams'], { mode: 'teams', seats: [0] }],
    ['Welcome', 'yielding as an unknown word', ['yielding'], 'Soon'],
    ['Welcome', 'yielding in lower case', ['yielding'], 'endofturn'],
    ['Welcome', 'yielding as a number', ['yielding'], 1],
    ['Welcome', 'yielding as a flag', ['yielding'], true],
    ['Welcome', 'yielding as a prototype name', ['yielding'], 'toString'],
    ['Yielding', 'until as an unknown word', ['until'], 'Soon'],
    ['Yielding', 'until in lower case', ['until'], 'mine'],
    ['Yielding', 'until as a number', ['until'], 0],
    ['Yielding', 'until as an object', ['until'], { EndOfTurn: true }],
    ['Yielding', 'until as a prototype name', ['until'], '__proto__'],
    ['Welcome', 'stops as null', ['stops'], null],
    ['Welcome', 'stops as one stop', ['stops'], { side: 'Own', step: 'Main1', keep: true }],
    ['Welcome', 'stops as text', ['stops'], 'Main1'],
    ['Welcome', 'a stop that is text', ['stops', '0'], 'Main1'],
    ['Welcome', 'a stop that is null', ['stops', '1'], null],
    ['Welcome', 'a stop without a side', ['stops', '0', 'side'], undefined],
    ['Welcome', 'a stop without a step', ['stops', '0', 'step'], undefined],
    ['Welcome', 'a side that is unknown', ['stops', '0', 'side'], 'Both'],
    ['Welcome', 'a side in lower case', ['stops', '0', 'side'], 'own'],
    ['Welcome', 'a side as a number', ['stops', '0', 'side'], 0],
    ['Welcome', 'a side from the prototype', ['stops', '0', 'side'], 'toString'],
    ['Welcome', 'a step that is unknown', ['stops', '0', 'step'], 'Combat'],
    ['Welcome', 'a step in lower case', ['stops', '0', 'step'], 'main1'],
    ['Welcome', 'a step with a space', ['stops', '0', 'step'], 'Main 1'],
    ['Welcome', 'a step as a number', ['stops', '0', 'step'], 3],
    ['Welcome', 'a step from the prototype', ['stops', '0', 'step'], '__proto__'],
    ['Welcome', 'a stop without keep', ['stops', '0', 'keep'], undefined],
    ['Welcome', 'keep as text', ['stops', '0', 'keep'], 'yes'],
    ['Welcome', 'keep as a number', ['stops', '1', 'keep'], 1],
    ['Welcome', 'keep as null', ['stops', '1', 'keep'], null],
    ['Welcome', 'a stop listed twice', ['stops', '1'], { side: 'Own', step: 'Main1', keep: true }],
    [
      'Welcome',
      'a stop listed twice with another keep',
      ['stops', '1'],
      { side: 'Own', step: 'Main1', keep: false },
    ],
    ['Welcome', 'full_control as an unknown word', ['full_control'], 'Always'],
    ['Welcome', 'full_control in lower case', ['full_control'], 'held'],
    ['Welcome', 'full_control as a flag', ['full_control'], true],
    ['Welcome', 'full_control as null', ['full_control'], null],
    ['Welcome', 'full_control as a prototype name', ['full_control'], 'constructor'],
    ['Stops', 'stops as null', ['stops'], null],
    ['Stops', 'stops as one stop', ['stops'], { side: 'Own', step: 'Main1', keep: true }],
    ['Stops', 'a stop that is text', ['stops', '0'], 'Upkeep'],
    ['Stops', 'a side that is unknown', ['stops', '0', 'side'], 'Both'],
    ['Stops', 'a step that is unknown', ['stops', '1', 'step'], 'Combat'],
    ['Stops', 'a step in lower case', ['stops', '1', 'step'], 'declareblockers'],
    ['Stops', 'a stop without a step', ['stops', '1', 'step'], undefined],
    ['Stops', 'a stop without keep', ['stops', '1', 'keep'], undefined],
    ['Stops', 'keep as text', ['stops', '0', 'keep'], 'false'],
    ['Stops', 'keep as a number', ['stops', '1', 'keep'], 0],
    ['Stops', 'keep as null', ['stops', '0', 'keep'], null],
    ['Stops', 'keep as an object', ['stops', '0', 'keep'], { value: true }],
    ['Stops', 'a stop listed twice', ['stops', '1'], { side: 'Own', step: 'Upkeep', keep: false }],
    [
      'Stops',
      'a stop listed twice with another keep',
      ['stops', '1'],
      { side: 'Own', step: 'Upkeep', keep: true },
    ],
    ['FullControl', 'mode as an unknown word', ['mode'], 'Always'],
    ['FullControl', 'mode in lower case', ['mode'], 'nextwindow'],
    ['FullControl', 'mode as a flag', ['mode'], false],
    ['FullControl', 'mode as null', ['mode'], null],
    ['FullControl', 'mode as a number', ['mode'], 1],
    ['FullControl', 'mode as an object', ['mode'], { Held: true }],
    ['FullControl', 'mode as a prototype name', ['mode'], 'hasOwnProperty'],
    ['Decision', 'id as text', ['id'], '7'],
    ['Decision', 'id as negative', ['id'], -3],
    ['Decision', 'deadline_ms as text', ['deadline_ms'], '10000'],
    ['Decision', 'deadline_ms as a fraction', ['deadline_ms'], 99.5],
    ['Decision', 'deadline_ms as negative', ['deadline_ms'], -1],
    ['Decision', 'deadline_ms as null', ['deadline_ms'], null],
    ['Decision', 'show_after_ms as text', ['show_after_ms'], '3000'],
    ['Decision', 'show_after_ms as a fraction', ['show_after_ms'], 0.5],
    ['Decision', 'show_after_ms as negative', ['show_after_ms'], -1],
    ['Decision', 'show_after_ms as null', ['show_after_ms'], null],
    ['Bank', 'seat as text', ['seat'], '1'],
    ['Bank', 'seat as negative', ['seat'], -1],
    ['Bank', 'bank as text', ['bank'], '2'],
    ['Bank', 'bank as a fraction', ['bank'], 1.5],
    ['Bank', 'bank as null', ['bank'], null],
    ['Working', 'an unknown stage', ['stage'], 'Later'],
    ['Presence', 'seat as text', ['seat'], '1'],
    ['Presence', 'connected as text', ['connected'], 'yes'],
    ['Presence', 'deadline_ms as text', ['deadline_ms'], '9000'],
    ['Presence', 'deadline_ms as negative', ['deadline_ms'], -5],
    ['Deciding', 'seats as text', ['seats'], 'Bob'],
    ['Deciding', 'seat as text', ['seats', '0', 'seat'], '1'],
    ['Deciding', 'kind as a number', ['seats', '0', 'kind'], 3],
    ['Spectators', 'a negative count', ['count'], -1],
    ['Spectators', 'count as text', ['count'], '2'],
    ['Spectators', 'watchers as text', ['watchers'], 'Gina'],
    ['Spectators', 'a name as a number', ['watchers', '0', 'name'], 3],
    ['Spectators', 'a side as text', ['watchers', '0', 'side'], '1'],
    ['Spectators', 'table_only as text', ['watchers', '2', 'table_only'], 'yes'],
    ['Watching', 'a side as text', ['side'], '1'],
    ['Watching', 'a negative side', ['side'], -1],
    ['Watching', 'table_only as text', ['table_only'], 'yes'],
    ['HandHidden', 'on as text', ['on'], 'yes'],
    ['Withdrawn', 'decision as text', ['decision'], '7'],
    ['Withdrawn', 'played as text', ['played'], 'no'],
    ['PassHeld', 'held as text', ['held'], 'yes'],
    ['DecksRevealed', 'decks as text', ['decks'], 'Bob'],
    ['DecksRevealed', 'a seat as text', ['decks', '0', 'seat'], '1'],
    ['DecksRevealed', 'a name as a number', ['decks', '0', 'name'], 3],
    ['DeckPictures', 'cards as text', ['cards'], 'all'],
    ['DeckPictures', 'no faces', ['cards', '0', 'faces'], 0],
    ['DeckPictures', 'an oracle id as a number', ['cards', '0', 'identity', 'oracle_id'], 3],
    ['DeckPictures', 'a printing id as null', ['cards', '0', 'identity', 'printing_id'], null],
    ['CardsSeen', 'cards as text', ['cards'], 'all'],
    ['CardsSeen', 'a seat as text', ['cards', '0', 'seat'], '1'],
    ['CardsSeen', 'a negative count', ['cards', '0', 'count'], -1],
    ['CardsSeen', 'a name as null', ['cards', '1', 'name'], null],
    ['TakeBackOffer', 'offer as text', ['offer'], 'Shock'],
    ['TakeBackOffer', 'an unknown kind', ['offer', 'kind'], 'Spell'],
    ['TakeBackOffer', 'a kind that is a prototype name', ['offer', 'kind'], 'toString'],
    ['TakeBackOffer', 'player as text', ['offer', 'player'], '0'],
    ['TakeBackOffer', 'at as negative', ['offer', 'at'], -1],
    ['TakeBackOffer', 'name as null', ['offer', 'name'], null],
    ['TakeBackAsked', 'offer as null', ['offer'], null],
    ['TakeBackAsked', 'waiting as a seat', ['waiting'], 1],
    ['TakeBackAsked', 'a waiting seat as text', ['waiting', '0'], 'Bo'],
    ['TakeBackAsked', 'deadline_ms as a fraction', ['deadline_ms'], 1.5],
    ['TakeBackEnded', 'an unknown outcome', ['outcome', 'type'], 'Vetoed'],
    ['TakeBackEnded', 'a decline without a seat', ['outcome', 'by'], undefined],
    ['TakeBackEnded', 'outcome as text', ['outcome'], 'Approved'],
    ['TakeBackRefused', 'an unknown reason', ['reason'], 'Bored'],
    ['TakeBackRefused', 'reason as an object', ['reason'], { Off: {} }],
    ['Snapshot', 'rewound as text', ['rewound'], 'yes'],
    ['Decision', 'decision as text', ['decision'], 'Priority'],
    ['Decision', 'player as text', ['decision', 'player'], 'me'],
    ['Decision', 'kind as text', ['decision', 'kind'], 'Priority'],
    ['Decision', 'kind with two variants', ['decision', 'kind'], { Priority: {}, Discard: {} }],
    ['Decision', 'kind with an empty body', ['decision', 'kind'], {}],
    ['Decision', 'kind with a non-object body', ['decision', 'kind'], { Priority: 3 }],
    ['Snapshot', 'seq as text', ['seq'], '3'],
    ['Snapshot', 'state as a list', ['state'], []],
    ['Snapshot', 'state without players', ['state', 'players'], undefined],
    ['Snapshot', 'state objects as an object', ['state', 'objects'], {}],
    ['Snapshot', 'log as text', ['log'], 'none'],
    ['Snapshot', 'log as an object', ['log'], {}],
    ['Snapshot', 'log as null', ['log'], null],
    ['Snapshot', 'names as text', ['names'], 'none'],
    ['Snapshot', 'names as null', ['names'], null],
    ['Events', 'shown as text', ['shown'], 'none'],
    ['Events', 'a shown card without an id', ['shown'], [{ name: 'Bear' }]],
    ['Events', 'from_seq as a fraction', ['from_seq'], 1.5],
    ['Events', 'from_seq as negative', ['from_seq'], -1],
    ['Events', 'from_seq as text', ['from_seq'], '0'],
    ['Events', 'events as text', ['events'], 'none'],
    ['Events', 'an event that is a number', ['events', '0'], 5],
    ['Events', 'an event with no wrapper', ['events', '0'], {}],
    [
      'Events',
      'an event with both wrappers',
      ['events', '0'],
      { Public: 'MulliganPhaseBegan', Hidden: 'ObjectLeftGame' },
    ],
    ['Events', 'an event with an unusable body', ['events', '0'], { Public: 1 }],
    ['Events', 'table as null', ['table'], null],
    ['Events', 'the turn without an active player as text', ['table', 'turn', 'active_left'], 'yes'],
    ['Events', 'the turn without an active player as a number', ['table', 'turn', 'active_left'], 1],
    ['Events', 'the turn without an active player as null', ['table', 'turn', 'active_left'], null],
    ['Events', 'table players as text', ['table', 'players'], 'x'],
    ['Events', 'a player seat as text', ['table', 'players', '0', 'seat'], 'a'],
    ['Events', 'a player life as a fraction', ['table', 'players', '0', 'life'], 1.5],
    ['Events', 'a hand without a count', ['table', 'players', '0', 'hand'], {}],
    ['Events', 'a hand with cards as text', ['table', 'players', '0', 'hand', 'cards'], 'abc'],
    ['Events', 'a mana pool of the wrong length', ['table', 'players', '0', 'mana', 'counts'], [1, 2]],
    ['Events', 'turn as null', ['table', 'turn'], null],
    ['Events', 'turn step as a number', ['table', 'turn', 'step'], 3],
    ['Events', 'priority as a number', ['table', 'priority'], 2],
    ['Events', 'battlefield as a list', ['table', 'battlefield'], []],
    ['Events', 'combat attackers as an object', ['table', 'combat', 'attackers'], {}],
    ['Events', 'result as an unknown word', ['table', 'result'], 'Won'],
    ['Events', 'result with a text winner', ['table', 'result'], { Winner: 'me' }],
    ['Events', 'viewer as negative', ['table', 'viewer'], -1],
    ['Events', 'objects as null', ['objects'], null],
    ['Events', 'an object id as text', ['objects', '0', 'id'], 'x'],
    ['Events', 'an object name as a number', ['objects', '0', 'name'], 5],
    ['Events', 'object types as text', ['objects', '0', 'types'], 'Creature'],
    ['Events', 'object power as text', ['objects', '0', 'power'], '2'],
    ['Events', 'an object cost as text', ['objects', '0', 'mana_cost'], '{1}{G}'],
    [
      'Events',
      'an object cost in the shape from before hybrid symbols',
      ['objects', '0', 'mana_cost'],
      { generic: 1, colorless: 0, colored: [0, 0, 0, 0, 1] },
    ],
    [
      'Events',
      'object permanent as junk',
      ['objects', '0', 'permanent'],
      { tapped: 'yes', damage: 0, summoning_sick: false },
    ],
    ['Events', 'gone with a fraction', ['gone'], [1.5]],
    ['Events', 'gone as a number', ['gone'], 3],
    ['Chat', 'text as a number', ['text'], 5],
    ['Chat', 'from as text', ['from'], 'me'],
    ['Error', 'an unknown code', ['code'], 'Nope'],
    ['Error', 'a numeric code', ['code'], 4],
    ['Error', 'a code from the prototype', ['code'], 'toString'],
    ['Error', 'message as null', ['message'], null],
    ['GameOver', 'an unknown word as result', ['result'], 'Win'],
    ['EndedByAdmin', 'a reason that is a number', ['reason'], 5],
    ['EndedByAdmin', 'a reason that is null', ['reason'], null],
    ['GameOver', 'a winner that is text', ['result'], { Winner: 'x' }],
    ['GameOver', 'a winner with company', ['result'], { Winner: 0, Draw: true }],
    ['GameOver', 'a team that is negative', ['result'], { Team: -1 }],
    ['GameOver', 'a team with a winner', ['result'], { Team: 0, Winner: 1 }],
    [
      'Events',
      'teams of the wrong shape in the house rules',
      ['table', 'house_rules'],
      { teams: { mode: 'teams' } },
    ],
    ['GameOver', 'result as null', ['result'], null],
  ]

  it.each(wrongTypes)('%s with %s is a bad_shape error', (type, _what, path, value) => {
    const frame = parseFrame(wire(put(samples[type], path, value)))
    expect(frame).toMatchObject({
      ok: false,
      error: { kind: 'bad_shape', detail: expect.stringContaining(`${type}: `) },
    })
  })

  it('reads the roster exactly as the server writes it, and hands on every field unchanged', () => {
    // The text `crates/mtg-server/tests/ws_lobby.rs` asserts the server sends for a lobby of three seats.
    const text =
      '{"type":"Lobby","seats":[{"seat":0,"name":"Ada","connected":true,"ready":false},' +
      '{"seat":1,"name":"Bo","connected":false,"ready":false},' +
      '{"seat":2,"name":"Cy of the Many Long Names Indeed","connected":false,"ready":false}],"needed":3}'
    expect(parseFrame(text)).toEqual({
      ok: true,
      message: {
        type: 'Lobby',
        needed: 3,
        seats: [
          { seat: 0, name: 'Ada', connected: true, ready: false },
          { seat: 1, name: 'Bo', connected: false, ready: false },
          { seat: 2, name: 'Cy of the Many Long Names Indeed', connected: false, ready: false },
        ],
      },
    })
  })

  it('accepts a roster of any size the server can send, and names of any kind', () => {
    for (const count of [1, 2, 6, 12]) {
      const seats = Array.from({ length: count }, (_, seat) => ({
        seat,
        name: seat % 2 === 0 ? 'Ünïcode "quoted" \\ name' : '',
        connected: seat % 3 === 0,
        ready: seat % 2 === 0,
      }))
      expect(parseFrame(wire({ type: 'Lobby', seats, needed: count })).ok).toBe(true)
    }
  })

  it('keeps the deadline of a decision on a clock and leaves the field out of one without', () => {
    const clocked = { ...samples.Decision, deadline_ms: 10_000 }
    expect(parseFrame(wire(clocked))).toEqual({ ok: true, message: clocked })
    const plain = parseFrame(wire(samples.Decision))
    expect(plain.ok && 'deadline_ms' in plain.message).toBe(false)
    expect(parseFrame(wire({ ...samples.Decision, deadline_ms: 0 })).ok).toBe(true)
  })

  it('keeps the delay before the countdown shows and leaves the field out when there is none', () => {
    const delayed = { ...samples.Decision, deadline_ms: 10_000, show_after_ms: 3_000 }
    expect(parseFrame(wire(delayed))).toEqual({ ok: true, message: delayed })
    const plain = parseFrame(wire({ ...samples.Decision, deadline_ms: 10_000 }))
    expect(plain.ok && 'show_after_ms' in plain.message).toBe(false)
  })

  it('keeps what asks a decision whole and refuses one that is malformed', () => {
    const run = {
      id: 4,
      index: 2,
      entries: [{ source: 9, name: 'Impact Tremors', text: 'It deals 1 damage.', done: true }, {}],
    }
    const whole = {
      stack: 3,
      resolving: true,
      source: 9,
      name: 'Brainstorm',
      ability: 1,
      text: 'Draw three cards. Put two cards from your hand on top of your library in any order.',
      clause: [18, 83],
      foreign: true,
      cause: { object: 5, name: 'Bear', entered: true },
      run,
    }
    for (const asking of [
      {},
      { name: 'Brainstorm' },
      whole,
      { as_one: { times: 4 } },
      { as_one: { times: 2, cards: [3, 4], most_yes: 1 } },
      { as_one: { times: 1, then: { Cards: { source: 1, from: [2], min: 0, max: 1 } } } },
    ]) {
      const message = { ...samples.Decision, asking }
      expect(parseFrame(wire(message))).toEqual({ ok: true, message })
    }
    const plain = parseFrame(wire(samples.Decision))
    expect(plain.ok && 'asking' in plain.message).toBe(false)
    for (const wrong of [
      null,
      'x',
      { stack: 'x' },
      { source: -1 },
      { text: 3 },
      { clause: [1] },
      { clause: 'x' },
      { cause: { object: 1 } },
      { run: { id: 1, index: 1 } },
      { as_one: { cards: [1] } },
      { as_one: { times: 1, then: { Cards: { source: 1, min: 0, max: 1 } } } },
      { as_one: { times: 2, cards: 'x' } },
      { as_one: { times: 2, most_yes: -1 } },
      { run: { ...run, entries: [{ name: 3 }] } },
    ]) {
      expect(parseFrame(wire({ ...samples.Decision, asking: wrong })).ok, JSON.stringify(wrong)).toBe(false)
    }
  })

  it('keeps the steps of an announcement as sent and drops a frame whose steps have another shape', () => {
    const steps = [
      { back: 0, chose: { Option: { Label: 'Overload {6}{U}' } } },
      { back: 1, chose: { Costs: ['Kicker {5}'] } },
      { back: 2, chose: { Costs: [] } },
      { back: 3, chose: { Times: { cost: 'Multikicker {2}', times: 2 } } },
      { back: 4, chose: { Modes: ['Destroy target artifact.', ''] } },
      { back: 5, chose: { X: 3 } },
      { back: 6, chose: { Number: 7 } },
      { back: 7, chose: { Targets: [{ Player: 1 }, { Object: { id: 4, counter: 2 } }] } },
      { chose: { Shares: [[{ Player: 1 }, 2]] } },
      { chose: { Cards: { cards: [9], text: 'Sacrifice a creature.' } } },
      { back: 10, chose: { Later: 'a kind of a newer server' } },
    ]
    for (const sent of [[], steps]) {
      const message = { ...samples.Decision, asking: { source: 9, steps: sent } }
      expect(parseFrame(wire(message))).toEqual({ ok: true, message })
    }
    for (const wrong of [
      'x',
      [null],
      [{}],
      [{ back: 0 }],
      [{ back: -1, chose: { X: 1 } }],
      [{ chose: 'X' }],
      [{ chose: {} }],
      [{ chose: { X: 1, Number: 1 } }],
      [{ chose: { X: '3' } }],
      [{ chose: { Costs: 'Kicker' } }],
      [{ chose: { Modes: [1] } }],
      [{ chose: { Times: { cost: 'Kicker' } } }],
      [{ chose: { Targets: [1] } }],
      [{ chose: { Shares: [[{ Player: 1 }]] } }],
      [{ chose: { Cards: { cards: ['x'], text: '' } } }],
      [{ chose: { Option: 'Overload' } }],
    ]) {
      const message = { ...samples.Decision, asking: { source: 9, steps: wrong } }
      expect(parseFrame(wire(message)).ok, JSON.stringify(wrong)).toBe(false)
    }
  })

  it('accepts a draw, a winner and a winning team as results, also in a table view', () => {
    for (const result of ['Draw', { Winner: 3 }, { Team: 1 }]) {
      expect(parseFrame(wire({ type: 'GameOver', result })).ok).toBe(true)
      expect(parseFrame(wire(put(samples.Events, ['table', 'result'], result))).ok).toBe(true)
    }
  })

  it('hands on the teams of a roster and of the house rules of a table view, and leaves them out when absent', () => {
    const teams = { mode: 'two_headed_giant', seats: [0, 1] }
    expect(parseFrame(wire({ ...samples.Lobby, teams }))).toMatchObject({ ok: true, message: { teams } })
    const plain = parseFrame(wire(samples.Lobby))
    expect(plain.ok && 'teams' in plain.message).toBe(false)
    const rules = { starting_life: 30, teams: { mode: 'teams', seats: [0, 1, 0, 1] } }
    const view = parseFrame(wire(put(samples.Events, ['table', 'house_rules'], rules)))
    expect(view).toMatchObject({ ok: true, message: { table: { house_rules: rules } } })
  })

  it.each([null, 'Resolve', 'EndOfTurn', 'MyTurn', 'MyTurnThrough'])(
    'accepts %s as the yield of a Welcome and of a Yielding, and hands it on unchanged',
    (yielding) => {
      const welcome = { ...samples.Welcome, yielding }
      expect(parseFrame(wire(welcome))).toEqual({ ok: true, message: welcome })
      const notice = { type: 'Yielding', until: yielding }
      expect(parseFrame(wire(notice))).toEqual({ ok: true, message: notice })
    },
  )

  it('does not take a missing yield for none: the server always says which', () => {
    const { yielding: _yielding, ...without } = samples.Welcome ?? {}
    expect(parseFrame(wire(without))).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
    expect(parseFrame(wire({ type: 'Yielding' }))).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
  })

  it('names the yield field in the reason', () => {
    const frame = parseFrame(wire({ type: 'Yielding', until: 'Soon' }))
    expect(!frame.ok && frame.error.detail).toMatch(
      /Yielding: "until" must be Resolve, EndOfTurn, MyTurn, MyTurnThrough or null/,
    )
  })

  it('accepts every side and step as a stop, on its own and in a list, and hands it on unchanged', () => {
    // The server never lists Untap or Cleanup: whether a step can hold a stop is its rule, so the page only
    // checks that a step is one.
    for (const stops of [[], [everyStop[0]], everyStop]) {
      const welcome = { ...samples.Welcome, stops }
      expect(parseFrame(wire(welcome))).toEqual({ ok: true, message: welcome })
      const notice = { type: 'Stops', stops }
      expect(parseFrame(wire(notice))).toEqual({ ok: true, message: notice })
    }
    for (const stop of everyStop) {
      expect(parseFrame(wire({ type: 'Stops', stops: [stop] })).ok, JSON.stringify(stop)).toBe(true)
    }
  })

  it.each(MODES)('accepts %s as the Full Control mode of a Welcome and of a FullControl', (mode) => {
    const welcome = { ...samples.Welcome, full_control: mode }
    expect(parseFrame(wire(welcome))).toEqual({ ok: true, message: welcome })
    const notice = { type: 'FullControl', mode }
    expect(parseFrame(wire(notice))).toEqual({ ok: true, message: notice })
  })

  it('takes the same step on the two sides for two stops, and a side and step twice for a mistake', () => {
    const both = [
      { side: 'Own', step: 'Main1', keep: true },
      { side: 'Opponent', step: 'Main1', keep: true },
    ]
    expect(parseFrame(wire({ type: 'Stops', stops: both })).ok).toBe(true)
    expect(parseFrame(wire({ type: 'Stops', stops: [...both, both[0]] })).ok).toBe(false)
    // Whatever keep the repeat has: a seat holds one stop at a side and step.
    const other = { side: 'Own', step: 'Main1', keep: false }
    expect(parseFrame(wire({ type: 'Stops', stops: [...both, other] })).ok).toBe(false)
  })

  it('hands on the keep of every stop as the server said it, lasting or not', () => {
    const lasting = { side: 'Own', step: 'Main1', keep: true }
    const oneTurn = { side: 'Opponent', step: 'End', keep: false }
    for (const stops of [[lasting], [oneTurn], [lasting, oneTurn], [oneTurn, lasting]]) {
      const notice = { type: 'Stops', stops }
      expect(parseFrame(wire(notice))).toEqual({ ok: true, message: notice })
    }
  })

  it('does not take a stop without a keep for a one-turn stop: the server always says which', () => {
    const { keep: _keep, ...bare } = { side: 'Own', step: 'Main1', keep: true }
    for (const bad of [
      { type: 'Stops', stops: [bare] },
      { ...samples.Welcome, stops: [bare] },
    ]) {
      expect(parseFrame(wire(bad))).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
    }
  })

  it('does not take a missing list for none or a missing mode for Off: the server always says which', () => {
    const { stops: _stops, ...noStops } = samples.Welcome ?? {}
    const { full_control: _mode, ...noMode } = samples.Welcome ?? {}
    for (const bad of [noStops, noMode, { type: 'Stops' }, { type: 'FullControl' }]) {
      expect(parseFrame(wire(bad))).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
    }
  })

  it('names the stops and the mode in the reason', () => {
    const stops = parseFrame(wire({ type: 'Stops', stops: [{ side: 'Own', step: 'Combat', keep: true }] }))
    expect(!stops.ok && stops.error.detail).toMatch(
      /Stops: "stops" must be a list of stops \(side, step, keep\), each side and step once/,
    )
    const mode = parseFrame(wire({ type: 'FullControl', mode: 'Always' }))
    expect(!mode.ok && mode.error.detail).toMatch(/FullControl: "mode" must be Off, NextWindow or Held/)
    const welcome = parseFrame(wire({ ...samples.Welcome, full_control: 'Always' }))
    expect(!welcome.ok && welcome.error.detail).toMatch(
      /Welcome: "full_control" must be Off, NextWindow or Held/,
    )
  })

  it('reads decoded JSON the same way as a raw frame', () => {
    expect(parseMessage(samples.Chat)).toEqual({ ok: true, message: samples.Chat })
    expect(parseMessage('Chat')).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
  })
})

describe('parseFrame on what spells and abilities add to the wire', () => {
  const snapshot = {
    id: 5,
    counter: 0,
    controller: 0,
    owner: 0,
    zone: 'Battlefield',
    characteristics: { types: 4, colors: 0, power: 1, toughness: 1, abilities: [] },
    counters: [],
    attachments: [],
  }
  const events = [
    { Public: { SpellCast: { player: 0, object: 4, choices: { targets: [[{ Player: 1 }]] } } } },
    {
      Public: {
        AbilityPutOnStack: {
          object: 90,
          source: { id: 5, counter: 0 },
          snapshot,
          ability: 0,
          controller: 1,
          choices: { targets: [[{ Object: { id: 3, counter: 1 } }]], x: 2 },
        },
      },
    },
    { Public: { AbilityActivated: { player: 1, source: { id: 5, counter: 0 }, ability: 0 } } },
    { Public: { ResolutionBegan: { object: 90 } } },
    { Public: { ChoiceMade: { player: 1, choice: { Cards: [3, 4] } } } },
    {
      Public: {
        StepDone: { position: [1, 0, 2], bound: [['found', [{ Player: 1 }]]], snapshots: [snapshot] },
      },
    },
    { Public: { ResolutionEnded: { object: 90, outcome: 'Fizzled' } } },
    { Public: { ZoneChanged: { object: 3, from: 'Battlefield', to: { Graveyard: 0 }, cause: 'Destroyed' } } },
    { Public: { LifeGained: { player: 0, amount: 3 } } },
    { Public: { LifeLost: { player: 1, amount: 2 } } },
    { Hidden: { LibraryLooked: { player: 1, count: 2 } } },
    { Hidden: { Scried: { player: 1, top: 1, bottom: 1 } } },
    { Hidden: { ZoneChanged: { from: { Library: 1 }, to: { Hand: 1 }, cause: 'Moved' } } },
    { Hidden: { ChoiceMade: { player: 1 } } },
    { Hidden: { StepDone: { position: [2] } } },
  ]
  const ability = {
    id: 90,
    owner: 1,
    controller: 1,
    zone: 'Stack',
    name: 'Pinger',
    mana_cost: null,
    supertypes: [],
    types: [],
    subtypes: [],
    colors: [],
    power: null,
    toughness: null,
    abilities: [],
    permanent: null,
    kind: 'Ability',
    source: 5,
    targets: [[{ Player: 0 }]],
    targets_legal: [[true]],
  }

  it('accepts a decision of every kind, the effects’ ones included, and hands it on unchanged', () => {
    for (const [name, kind] of Object.entries(KINDS)) {
      const message = { type: 'Decision', id: 3, decision: { player: 0, kind } }
      expect(parseFrame(wire(message)), name).toEqual({ ok: true, message })
    }
  })

  it('accepts the events of spells and abilities, public and hidden, in a batch', () => {
    const batch = put(samples.Events, ['events'], events)
    expect(parseFrame(wire(batch))).toEqual({ ok: true, message: batch })
  })

  it('accepts a snapshot with the log it spans, as the server writes it, and one without', () => {
    const snapshot = put(samples.Snapshot, ['log'], events)
    expect(parseFrame(wire(snapshot))).toEqual({ ok: true, message: snapshot })
    expect(parseFrame(wire(samples.Snapshot))).toEqual({ ok: true, message: samples.Snapshot })
  })

  it('accepts a snapshot with the names of the objects its log mentions, and keeps them', () => {
    const names = [
      { object: 7, name: 'Goblin token' },
      { object: 9, name: 'Llanowar Elves' },
    ]
    const snapshot = put(put(samples.Snapshot, ['log'], events), ['names'], names)
    expect(parseFrame(wire(snapshot))).toEqual({ ok: true, message: snapshot })
    const alone = put(samples.Snapshot, ['names'], names)
    expect(parseFrame(wire(alone))).toEqual({ ok: true, message: alone })
  })

  it.each([
    ['text', 'Goblin token'],
    ['an entry with no object', { name: 'Goblin token' }],
    ['an object as text', { object: '7', name: 'Goblin token' }],
    ['an empty name', { object: 7, name: '' }],
    ['a name that is a number', { object: 7, name: 7 }],
  ])('refuses a snapshot whose names hold %s', (_what, entry) => {
    const snapshot = put(samples.Snapshot, ['names'], [entry])
    expect(parseFrame(wire(snapshot))).toMatchObject({ ok: false, error: { kind: 'bad_shape' } })
  })

  it('accepts an ability on the stack among the objects of a batch, with its source and targets', () => {
    const batch = put(samples.Events, ['objects'], [ability])
    expect(parseFrame(wire(batch))).toEqual({ ok: true, message: batch })
  })

  it('accepts a turn without an active player and one with, as the server writes them', () => {
    for (const left of [true, undefined]) {
      const batch = put(samples.Events, ['table', 'turn', 'active_left'], left)
      expect(parseFrame(wire(batch))).toMatchObject({ ok: true })
    }
  })

  it('accepts a card without the fields an ability adds, as the server writes it', () => {
    const card = { ...ability, kind: undefined, source: undefined, targets: undefined }
    const batch = put(samples.Events, ['objects'], [card])
    expect(parseFrame(wire(batch))).toMatchObject({ ok: true })
  })

  it('accepts the names of an object’s keywords, and an object without the field, as the server writes it', () => {
    const flyer = {
      ...ability,
      kind: undefined,
      source: undefined,
      targets: undefined,
      keywords: ['Flying', 'First strike'],
    }
    const batch = put(samples.Events, ['objects'], [flyer])
    expect(parseFrame(wire(batch))).toMatchObject({ ok: true })
    const none = { ...flyer, keywords: undefined }
    expect(parseFrame(wire(put(samples.Events, ['objects'], [none])))).toMatchObject({ ok: true })
  })

  it.each([
    ['a kind that is none of the three', { kind: 'Spell' }],
    ['a kind that is not text', { kind: 2 }],
    ['a source that is not an id', { source: -1 }],
    ['a source that is not a number', { source: 'Pinger' }],
    ['targets that are not a list of lists', { targets: [{ Player: 0 }] }],
    ['targets that are not a list', { targets: 'none' }],
    ['target legality that is not a list of lists', { targets_legal: [true] }],
    ['keywords that are text', { keywords: 'Flying' }],
    ['keywords that are not all text', { keywords: ['Flying', 2] }],
    ['keywords that are null', { keywords: null }],
  ])('refuses an object with %s', (_what, change) => {
    const batch = put(samples.Events, ['objects'], [{ ...ability, ...change }])
    expect(parseFrame(wire(batch))).toMatchObject({
      ok: false,
      error: { kind: 'bad_shape', detail: expect.stringContaining('objects') },
    })
  })
})

describe('the refusal of an Error', () => {
  const error = (refusal: unknown): unknown => ({
    type: 'Error',
    code: 'IllegalAnswer',
    message: 'no',
    refusal,
  })
  const refusalIn = (frame: unknown): unknown => {
    const parsed = parseMessage(frame)
    return parsed.ok && parsed.message.type === 'Error' ? parsed.message.refusal : 'not an Error'
  }

  it.each<[string, unknown, unknown]>([
    [
      'a plain detail',
      { object: 3, reason: 'Cost', why: 'Tapped' },
      { object: 3, reason: 'Cost', why: 'Tapped' },
    ],
    [
      'a target',
      { object: 3, reason: 'Targets', why: { Target: { needs: 'a spell on the stack', zone: 'Stack' } } },
      { object: 3, reason: 'Targets', why: { Target: { needs: 'a spell on the stack', zone: 'Stack' } } },
    ],
    [
      'an ability',
      { object: 3, ability: { object: 3, ability: 1 }, reason: 'Mana' },
      { object: 3, ability: { object: 3, ability: 1 }, reason: 'Mana' },
    ],
    [
      'a detail it cannot read',
      { object: 3, reason: 'Targets', why: { Target: { zone: 1 } } },
      { object: 3, reason: 'Targets' },
    ],
    ['an unknown reason', { object: 3, reason: 'Nope' }, undefined],
    ['no object', { reason: 'Mana' }, undefined],
    ['none', undefined, undefined],
  ])('keeps %s as the session can read it', (_, given, kept) => {
    expect(refusalIn(error(given))).toEqual(kept)
  })
})

describe('parseFrame on take-backs', () => {
  it('reads a Snapshot marked rewound, and leaves the flag out while false', () => {
    const rewound = parseFrame(wire({ ...samples.Snapshot, rewound: true }))
    expect(rewound.ok && rewound.message).toMatchObject({ type: 'Snapshot', rewound: true })
    const plain = parseFrame(wire({ ...samples.Snapshot, rewound: false }))
    expect(plain.ok && 'rewound' in plain.message).toBe(false)
  })

  it('reads an offer of nothing as null', () => {
    const frame = parseFrame(wire({ type: 'TakeBackOffer', offer: null }))
    expect(frame.ok && frame.message).toEqual({ type: 'TakeBackOffer', offer: null })
  })

  it.each(['Cast', 'Activation', 'Land'])('reads an offer to take back a %s', (kind) => {
    const offer = { player: 2, kind, name: 'Shock', at: 4 }
    const frame = parseFrame(wire({ type: 'TakeBackOffer', offer }))
    expect(frame.ok && frame.message).toEqual({ type: 'TakeBackOffer', offer })
  })

  it.each([
    { type: 'Approved' },
    { type: 'Declined', by: 1 },
    { type: 'TimedOut', by: 2 },
    { type: 'Withdrawn' },
  ])('reads the outcome $type', (outcome) => {
    const frame = parseFrame(wire({ ...samples.TakeBackEnded, outcome }))
    expect(frame.ok && frame.message).toMatchObject({ outcome })
  })

  it.each([
    'Off',
    'Nothing',
    'MovedOn',
    'OtherPlayerActed',
    'CardDrawn',
    'CardRevealed',
    'LibrarySearched',
    'LibraryShuffled',
    'Random',
  ])('reads the refusal %s', (reason) => {
    const frame = parseFrame(wire({ type: 'TakeBackRefused', reason }))
    expect(frame.ok && frame.message).toEqual({ type: 'TakeBackRefused', reason })
  })
})
