/** Goal: the news a player's turn begins with names what came, grew or changed hands since their last turn ended, in every form of turn, opens with their turn and closes with their first play, and lands and shrunk or unchanged permanents are no news. */
import { describe, expect, it } from 'vitest'
import type { Event, EventView, ObjectView, StateView, Teams } from '@/protocol/generated'
import { newsOf, sinceAfter, sinceSnapshot } from './sinceTurn'
import type { SinceTurn } from './sinceTurn'

const creature = (id: number, over: Partial<ObjectView> = {}): ObjectView => ({
  id,
  owner: 1,
  controller: 1,
  zone: 'Battlefield',
  name: 'Bear',
  mana_cost: null,
  supertypes: [],
  types: ['Creature'],
  subtypes: [],
  colors: [],
  power: 2,
  toughness: 2,
  abilities: [],
  permanent: { tapped: false, damage: 0, summoning_sick: false },
  ...over,
})

const view = (number: number, active: number, teams?: Teams): StateView =>
  ({
    turn: { number, round: 1, active, step: 'Main1' },
    ...(teams === undefined ? {} : { house_rules: { teams } }),
  }) as unknown as StateView

const by = (objects: readonly ObjectView[]) => Object.fromEntries(objects.map((one) => [one.id, one]))
const told = (event: Exclude<Event, string>): EventView => ({ Public: event })

interface Moment {
  view: StateView
  objects: readonly ObjectView[]
  events?: readonly EventView[]
}

/** The news after `moments`, one batch leading to each from the one before, for seat 0. */
const after = (moments: readonly Moment[], seat: number | null = 0): SinceTurn | null => {
  let since: SinceTurn | null = null
  moments.slice(1).forEach((now, at) => {
    const before = moments[at] as Moment
    since = sinceAfter(
      since,
      { view: before.view, objects: by(before.objects) },
      now.view,
      now.events ?? [],
      seat,
    )
  })
  return since
}

const old = creature(1)
const mine: Moment = { view: view(1, 0), objects: [old] }
const theirs: Moment = { view: view(2, 1), objects: [old] }

describe('the news of a turn', () => {
  it.each<[string, ObjectView, string | null]>([
    ['a permanent that came', creature(2), 'New'],
    ['a land that came', creature(2, { types: ['Land'], power: null, toughness: null }), null],
    ['a creature land that came', creature(2, { types: ['Land', 'Creature'] }), 'New'],
    ['one that stayed the same', old, null],
    ['one that grew', creature(1, { power: 5 }), 'Grew'],
    ['one that shrank', creature(1, { toughness: 1 }), null],
    ['one that changed hands', creature(1, { controller: 0, power: 5 }), 'Taken'],
    ['one with a stun counter', creature(1, { counters: [[{ Other: 'stun' }, 1]] }), null],
    ['a planeswalker with more loyalty', creature(1, { counters: [['loyalty', 4]] }), 'Grew'],
    ['a card in a graveyard', creature(2, { zone: { Graveyard: 1 } }), null],
  ])('%s', (_what, now, news) => {
    const since = after([mine, theirs, { view: view(3, 0), objects: [now] }])
    expect(newsOf(since, now)).toBe(news)
  })

  const GIANT: Teams = { mode: 'two_headed_giant', seats: [0, 0, 1, 1] }
  it.each<[string, readonly Moment[], number | null, boolean]>([
    ['their own turn', [mine, theirs, { ...mine, view: view(3, 0) }], 0, true],
    ["another seat's turn", [mine, theirs, { ...theirs, view: view(3, 2) }], 0, false],
    ['a turn right after their own', [mine, { ...mine, view: view(2, 0) }], 0, true],
    ['the first turn they are seen in', [theirs, { ...mine, view: view(3, 0) }], 0, false],
    [
      "a turn led by their Two-Headed Giant's other head",
      [
        { ...mine, view: view(1, 0, GIANT) },
        { ...theirs, view: view(2, 2, GIANT) },
        { ...mine, view: view(3, 0, GIANT) },
      ],
      1,
      true,
    ],
    ['a watcher', [mine, theirs, { ...mine, view: view(3, 0) }], null, false],
  ])('is open in %s', (_what, moments, seat, open) => {
    expect(after(moments, seat)?.open ?? false).toBe(open)
  })

  it.each<[string, Exclude<Event, string>, boolean]>([
    ['a land of their own', { LandPlayed: { player: 0, object: 9 } }, false],
    ['a spell of their own', { SpellCast: { player: 0, object: 9 } }, false],
    [
      'an ability of their own',
      { AbilityActivated: { player: 0, source: { id: 9, counter: 0 }, ability: 0 } } as never,
      false,
    ],
    ['an attack', { AttackersDeclared: { player: 0, attackers: [[1, { Player: 1 }]] } }, false],
    ['no attack', { AttackersDeclared: { player: 0, attackers: [] } }, true],
    ["another seat's spell", { SpellCast: { player: 1, object: 9 } }, true],
    ['a pass', { PriorityPassed: { player: 0 } } as never, true],
  ])('after %s', (_what, event, open) => {
    const turn: Moment = { view: view(3, 0), objects: [old] }
    const since = after([mine, theirs, turn, { ...turn, events: [told(event)] }, turn])
    expect(since?.open).toBe(open)
  })
})

describe('a page that comes back', () => {
  const began = (number: number, active: number): EventView =>
    told({ TurnBegan: { number, active } } as never)
  const came = (object: number): EventView => told({ SpellResolved: { object } })
  const token = (object: number): EventView =>
    told({ TokenCreated: { object, controller: 1, name: 'Bear' } } as never)
  const land = told({ LandPlayed: { player: 0, object: 9 } })
  const now = { view: view(5, 0), objects: by([old, creature(2), creature(3)]) }
  const none = { view: null, objects: {} }
  const round = [began(1, 0), came(1), land, began(2, 1), came(2), token(3), began(5, 0)]

  it.each<[string, readonly EventView[], (string | null)[]]>([
    ['the whole round', round, [null, 'New', 'New']],
    ['a play already made', [...round, land], [null, null, null]],
    ['a history that starts after their last turn', round.slice(3), [null, null, null]],
  ])('reads %s from its history', (_what, history, news) => {
    const since = sinceSnapshot(null, none, now, { history, rewound: false }, 0)
    expect([1, 2, 3].map((id) => newsOf(since, now.objects[id] as ObjectView))).toEqual(news)
  })

  // As the server tells it: a permanent spell has no change of zone, it resolves.
  it.each<[string, Exclude<Event, string>]>([
    ['a permanent spell that resolved', { SpellResolved: { object: 2 } }],
    [
      'a card put onto the battlefield',
      { ZoneChanged: { object: 2, from: 'Exile', to: 'Battlefield', cause: 'Effect' } } as never,
    ],
    ['a token', { TokenCreated: { object: 2 } } as never],
    ['a land that is a creature', { LandPlayed: { player: 1, object: 2 } } as never],
    ['a permanent that entered', { Entered: { object: 2, tapped: false, controller: 1 } } as never],
  ])('knows by its history %s', (_what, event) => {
    const history = [...round.slice(0, 4), told(event), began(5, 0)]
    const since = sinceSnapshot(null, none, now, { history, rewound: false }, 0)
    expect(since?.then.has(2)).toBe(false)
  })

  it('keeps what it held, whatever plays its history tells of earlier turns', () => {
    const held = after([mine, theirs, { view: view(5, 0), objects: [old] }])
    expect(sinceSnapshot(held, now, now, { history: round, rewound: false }, 0)).toEqual(held)
  })

  it('opens the news again for a play taken back', () => {
    const turn: Moment = { view: view(5, 0), objects: [old, creature(2), creature(3)] }
    const closed = after([mine, theirs, turn, { ...turn, events: [land] }])
    expect(closed?.open).toBe(false)
    expect(sinceSnapshot(closed, now, now, { history: round, rewound: true }, 0)?.open).toBe(true)
  })
})
