/** Goal: a round keeps what left the table with its cause (a spell, an ability's source, the attack), what was given up as a price without one, who attacked whom, who lost life to what and who went out, forgets what came back, never takes a secret, and is the same however its events are cut into batches. */
import { describe, expect, it } from 'vitest'
import type { Event, EventView, ObjectId } from '@/protocol/generated'
import { NO_ROUND, roundAfter } from './round'
import type { Round, Seen } from './round'

const CARDS: Record<ObjectId, Seen> = {
  1: { name: 'Wrath', seat: 1, owner: 1 },
  2: { name: 'Bear', seat: 0, owner: 0, creature: true },
  3: { name: 'Elf', seat: 2, owner: 2, creature: true },
  4: { name: 'Altar', seat: 1, owner: 1 },
}
const look = (id: ObjectId): Seen | undefined => CARDS[id]
const events = (...list: readonly unknown[]): EventView[] =>
  list.map((event) => ({ Public: event as Exclude<Event, string> }))
const after = (...list: readonly unknown[]): Round => roundAfter(NO_ROUND, events(...list), look)

const turn = (active: number) => ({ TurnBegan: { number: 2, active } })
const step = (name: string) => ({ StepBegan: { step: name } })
const cast = { SpellCast: { player: 1, object: 1 } }
const put = { AbilityPutOnStack: { object: 90, source: { id: 4, counter: 0 }, controller: 1 } }
const begins = (object: number) => ({ ResolutionBegan: { object } })
const ends = (object: number) => ({ ResolutionEnded: { object, outcome: 'Resolved' } })
const dies = (object: number) => ({ CreatureDied: { object, cause: 'LethalDamage' } })
const moves = (object: number, to: unknown, cause = 'Destroyed') => ({
  ZoneChanged: { object, from: 'Battlefield', to, cause },
})
const hurts = (player: number, amount: number, form?: unknown) => ({
  DamageDealt: { source: 3, target: { Player: player }, amount, ...(form === undefined ? {} : { form }) },
})

const WRATH = { seat: 1, card: 'Wrath' }
const ALTAR = { seat: 1, card: 'Altar' }

describe('what left the table', () => {
  it.each<[string, unknown[], unknown]>([
    ['to a spell', [cast, begins(1), moves(2, { Graveyard: 0 })], { why: WRATH, to: 'away' }],
    [
      'to an ability, by its source',
      [put, begins(90), moves(2, 'Exile', 'Exiled')],
      { why: ALTAR, to: 'away' },
    ],
    ['a moment after the spell', [cast, begins(1), ends(1), dies(2)], { why: WRATH, to: 'away' }],
    ['in combat', [turn(2), step('CombatDamage'), dies(2)], { why: { seat: 2, card: null }, to: 'away' }],
    ['back to the hand', [cast, begins(1), moves(2, { Hand: 0 })], { why: WRATH, to: 'hand' }],
    ['as a price', [cast, moves(2, { Graveyard: 0 }, 'Sacrificed')], { why: null, to: 'sacrificed' }],
    [
      'as a price after another spell',
      [cast, begins(1), ends(1), moves(2, { Graveyard: 0 }, 'Sacrificed')],
      { why: null, to: 'sacrificed' },
    ],
    [
      'as the spell asks',
      [cast, begins(1), moves(2, { Graveyard: 0 }, 'Sacrificed')],
      { why: WRATH, to: 'sacrificed' },
    ],
    ['in a later step, by nothing known', [cast, begins(1), ends(1), step('End'), dies(2)], { why: null }],
  ])('%s', (_how, list, told) => {
    const { gone } = after(...list)
    expect(gone).toHaveLength(1)
    expect(gone[0]).toMatchObject({ id: 2, name: 'Bear', seat: 0, ...(told as object) })
  })

  it.each([
    [
      'came back',
      [moves(2, 'Exile', 'Exiled'), { ZoneChanged: { object: 2, from: 'Exile', to: 'Battlefield' } }],
    ],
    [
      'entered again',
      [moves(2, 'Exile', 'Exiled'), { Entered: { object: 2, tapped: false, controller: 0 } }],
    ],
    ['phased out', [moves(2, 'PhasedOut', 'Moved')]],
    [
      'only moved elsewhere',
      [{ ZoneChanged: { object: 2, from: 'Stack', to: { Graveyard: 0 }, cause: 'Moved' } }],
    ],
  ])('is not gone: what %s', (_what, list) => {
    expect(after(...list).gone).toEqual([])
  })

  it('knows by the pile it went to whose a card is that nobody knows', () => {
    expect(after(moves(77, { Graveyard: 3 })).gone[0]).toMatchObject({ name: 'a card', seat: 3 })
  })
})

describe('the rest of a round', () => {
  it.each<[string, unknown, number | null]>([
    ['damage', hurts(0, 4), -4],
    ['damage that costs double', hurts(0, 4, { LossTimes: 2 }), -8],
    ['infect', hurts(0, 4, 'Infect'), null],
    ['a loss', { LifeLost: { player: 0, amount: 2 } }, -2],
    ['a gain', { LifeGained: { player: 0, amount: 2 } }, 2],
    ['life paid', { LifePaid: { player: 0, amount: 2 } }, null],
  ])('%s', (_what, event, amount) => {
    const { life } = after(turn(1), step('CombatDamage'), event)
    expect(life).toEqual(amount === null ? [] : [{ seat: 0, amount, why: { seat: 1, card: null } }])
  })

  it('keeps who attacked whom, who went out and whose cards were milled', () => {
    const round = after(
      {
        AttackersDeclared: {
          player: 1,
          attackers: [
            [4, { Player: 0 }],
            [3, { Player: 2 }],
            [1, { Planeswalker: 9 }],
          ],
        },
      },
      { AttackersDeclared: { player: 2, attackers: [] } },
      { PlayerLost: { player: 2, reason: 'Conceded' } },
      { ZoneChanged: { object: 2, from: { Library: 0 }, to: { Graveyard: 0 }, cause: 'Milled' } },
    )
    expect(round.attacks.map(({ seat, at }) => [seat, at])).toEqual([
      [1, 0],
      [1, 2],
    ])
    expect(round.out).toEqual([{ seat: 2, reason: 'Conceded' }])
    expect(round.milled).toEqual([0])
  })

  it('takes nothing from an event that hides its card', () => {
    const hidden: EventView[] = [{ Hidden: { CardDrawn: { player: 1 } } } as never, { Public: 'CombatEnded' }]
    expect(roundAfter(NO_ROUND, hidden, look)).toBe(NO_ROUND)
  })

  it('knows whose attack it was where the events begin within the turn', () => {
    const attacks = { AttackersDeclared: { player: 1, attackers: [[3, { Player: 0 }]] } }
    const round = after(attacks, step('CombatDamage'), hurts(0, 3))
    expect(round.life.map(({ why }) => why)).toEqual([{ seat: 1, card: null }])
  })

  const long: unknown[] = [
    turn(1),
    cast,
    begins(1),
    dies(2),
    dies(3),
    ends(1),
    moves(2, { Graveyard: 0 }),
    put,
    begins(90),
    moves(3, { Hand: 2 }),
    { Entered: { object: 2, tapped: false, controller: 0 } },
    turn(2),
    step('CombatDamage'),
    hurts(0, 3),
  ]
  it.each(long.map((_, cut) => cut))('is the same with its events cut into two batches at %i', (cut) => {
    const first = roundAfter(NO_ROUND, events(...long.slice(0, cut)), look)
    expect(roundAfter(first, events(...long.slice(cut)), look)).toEqual(after(...long))
  })
})
