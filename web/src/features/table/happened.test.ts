// Goal: what cost the viewer life or a permanent since they last chose is told with its cause (the spell or ability that was resolving, combat with its creatures), one sentence a source and the newest first; what the viewer's own cards did, what paid for a cost, what came back and what fell on others stays out. A creature that dies of state-based actions counts, and a card returned to the hand is not called lost.
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { Event, ObjectId, PlayerId, Step, Zone } from '@/protocol/generated'
import { happenedSince } from './happened'

const CARDS: Record<ObjectId, string> = {
  1: 'Shock',
  2: 'Goblin Trashmaster',
  3: 'Goblin',
  4: 'Goblin',
  5: 'Zada',
  6: 'Bear',
  7: 'Elf',
  8: 'Sol Ring',
  9: 'Island',
  10: 'Grave Tide',
}
const SEATS = ['Ana', 'Bo', 'Cy', 'Di']
const ABILITY = 20
const ownerOf = (id: ObjectId): PlayerId => ([6, 7, 8, 9].includes(id) ? 0 : 1)

const cast = (player: number, object: number): Event => ({ SpellCast: { player, object } })
const put = (controller: number, source: number, object = ABILITY): Event =>
  ({ AbilityPutOnStack: { object, source: { id: source, counter: 0 }, controller } }) as unknown as Event
const starts = (object: number): Event => ({ ResolutionBegan: { object } })
const ends = (object: number): Event =>
  ({ ResolutionEnded: { object, outcome: 'Resolved' } }) as unknown as Event
const step = (name: Step): Event => ({ StepBegan: { step: name } })
const moves = (object: number, back = false): Event =>
  ({
    ZoneChanged: {
      object,
      from: back ? { Graveyard: ownerOf(object) } : 'Battlefield',
      to: back ? 'Battlefield' : { Graveyard: ownerOf(object) },
      cause: 'Destroyed',
    },
  }) as Event
const dies = (object: number): Event =>
  ({ CreatureDied: { object, cause: 'LethalDamage' } }) as unknown as Event
const loses = (player: number, amount: number): Event => ({ LifeLost: { player, amount } })
const gains = (player: number, amount: number): Event => ({ LifeGained: { player, amount } })
const hits = (source: number, player: number, amount: number): Event => ({
  DamageDealt: { source, target: { Player: player }, amount },
})

/** The sentences for `events` when the viewer (Ana) chose after the first `chose` of them. */
const say = (events: readonly Event[], chose = 0, mates: readonly PlayerId[] = [0]): string[] =>
  happenedSince(
    events.map((event, seq) => ({ seq, event: { Public: event } }) as LogEntry),
    chose - 1,
    {
      viewer: 0,
      sharesLife: (seat) => mates.includes(seat),
      seat: (seat) => SEATS[seat] ?? '?',
      card: (id) => CARDS[id] ?? 'a card',
      owner: ownerOf,
      controller: () => undefined,
    },
  )

describe('what happened since the viewer chose', () => {
  it.each<[string, Event[], string[]]>([
    ['nothing', [], []],
    ['a spell', [cast(1, 1), starts(1), hits(1, 0, 2), ends(1)], ["Bo's Shock: −2 life."]],
    [
      "an ability, by its source's name",
      [put(2, 2), starts(ABILITY), moves(8), ends(ABILITY)],
      ["Cy's Goblin Trashmaster: you lost Sol Ring."],
    ],
    [
      'a cause without a player',
      [starts(10), moves(6), moves(7), ends(10)],
      ['Grave Tide: you lost Bear and Elf.'],
    ],
    [
      'a creature that dies of it once it has resolved',
      [cast(1, 1), starts(1), ends(1), moves(6)],
      ["Bo's Shock: you lost Bear."],
    ],
    [
      'combat with its creatures and its dead',
      [step('CombatDamage'), hits(3, 0, 1), hits(4, 0, 1), hits(5, 0, 3), moves(6)],
      ['Combat: −5 life by Goblin ×2 and Zada, you lost Bear.'],
    ],
    [
      'two causes, the newest first',
      [cast(1, 1), starts(1), loses(0, 1), ends(1), put(2, 2), starts(ABILITY), moves(8), ends(ABILITY)],
      ["Cy's Goblin Trashmaster: you lost Sol Ring.", "Bo's Shock: −1 life."],
    ],
    [
      'one source that did it again and again once, at the newest place',
      [
        ...[put(2, 2), starts(ABILITY), loses(0, 1), ends(ABILITY)],
        ...[starts(10), loses(0, 5), ends(10)],
        ...[put(2, 2, 21), starts(21), loses(0, 1), moves(8), ends(21)],
      ],
      ["Cy's Goblin Trashmaster: −2 life, you lost Sol Ring.", 'Grave Tide: −5 life.'],
    ],
    [
      'creatures that die of it by state-based actions',
      [put(1, 2), starts(ABILITY), ends(ABILITY), dies(6), dies(7), dies(3)],
      ["Bo's Goblin Trashmaster: you lost Bear and Elf."],
    ],
    [
      'the dead of combat by state-based actions',
      [step('CombatDamage'), hits(3, 0, 1), dies(6)],
      ['Combat: −1 life by Goblin, you lost Bear.'],
    ],
    ['life lost and won back by one cause', [starts(10), loses(0, 1), gains(0, 1), ends(10)], []],
    ["the viewer's own card", [cast(0, 1), starts(1), loses(0, 2), moves(6), ends(1)], []],
    ['a payment', [step('Main1'), loses(0, 2), moves(9)], []],
    ['what comes back', [starts(10), moves(6), moves(6, true), ends(10)], []],
    ['what falls on others', [starts(10), loses(1, 3), moves(3), ends(10)], []],
  ])('tells %s', (_what, events, words) => {
    expect(say(events)).toEqual(words)
  })

  const LOST = 'you lost Raging Swordtooth'
  it.each<[string, Zone, LogEntry['owners'], string]>([
    ['a library, where nobody sees it any more', { Library: 0 }, undefined, LOST],
    ['a hand', { Hand: 0 }, undefined, 'Raging Swordtooth back in your hand'],
    ["another player's library", { Library: 1 }, undefined, ''],
    ['exile, its owner in the log', 'Exile', { 12: 0 }, LOST],
    ["exile, another's by the log", 'Exile', { 12: 1 }, ''],
  ])('tells a permanent the page no longer knows that went to %s', (_what, to, owners, said) => {
    const log = [
      { seq: 0, event: { Public: starts(10) } },
      {
        seq: 1,
        event: { Public: { ZoneChanged: { object: 12, from: 'Battlefield', to, cause: 'Moved' } } },
        ...(owners === undefined ? {} : { owners }),
      },
    ] as LogEntry[]
    const words = happenedSince(log, -1, {
      viewer: 0,
      sharesLife: (seat) => seat === 0,
      seat: (seat) => SEATS[seat] ?? '?',
      card: (id) => (id === 12 ? 'Raging Swordtooth' : 'Grave Tide'),
      owner: () => undefined,
      controller: () => undefined,
    })
    expect(words).toEqual(said === '' ? [] : [`Grave Tide: ${said}.`])
  })

  it('starts after the last choice, but knows whose the spell from before it is', () => {
    const events = [cast(1, 1), starts(10), loses(0, 4), ends(10), starts(1), loses(0, 1), ends(1)]
    expect(say(events, 4)).toEqual(["Bo's Shock: −1 life."])
  })

  it("tells what fell on a teammate's life where the team shares it", () => {
    const events = [starts(10), loses(2, 2), ends(10)]
    expect(say(events)).toEqual([])
    expect(say(events, 0, [0, 2])).toEqual(['Grave Tide: −2 life.'])
  })

  it('counts what it does not name', () => {
    const events = [starts(10), ...[6, 7, 8, 9].map((id) => moves(id)), ends(10)]
    expect(say(events)).toEqual(['Grave Tide: you lost Bear, Elf, Sol Ring and 1 more.'])
  })
})
