// Goal: the awards of a game: every rule is reachable and says its number, a tie or a small number gives none, bots are compared and get none, no player gets two while others go without, at most three are given, a two-player game has no favourite, and every one of many made-up games keeps these rules.
import { describe, expect, it } from 'vitest'
import type { GameStats, SeatStats, StatKey } from '@/protocol/generated'
import { AWARDS, awardsOf, MAX_AWARDS } from './awards'
import { WIRE } from './dev/fixture'

type Values = Partial<Record<StatKey, number>>
const seat = (index: number, values: Values = {}, over: Partial<SeatStats> = {}): SeatStats => ({
  seat: index,
  name: ['Ana', 'Bo', 'Cy', 'Dee'][index] ?? `Seat ${index}`,
  bot: false,
  place: index + 1,
  commanders: [],
  values,
  against: [],
  hurt_on_turn: 1,
  ...over,
})
const game = (...seats: SeatStats[]): GameStats => ({ ...WIRE.game, seats })

describe('one award', () => {
  it.each(AWARDS.map((rule) => [rule.title, rule] as const))(
    '%s goes to the most, from a number worth telling, and not to two',
    (_, rule) => {
      const given = (first: number, second: number) =>
        awardsOf(game(seat(0, { [rule.key]: first }), seat(1, { [rule.key]: second })))
      expect(given(rule.least, 1)).toEqual([
        { id: rule.id, title: rule.title, seat: 0, text: rule.text(rule.least, seat(0)) },
      ])
      expect(given(rule.least - 1, 0)).toEqual([])
      expect(given(rule.least, rule.least)).toEqual([])
    },
  )

  it.each([
    ['first blood', [seat(0), seat(1, { first_blood: 1 })], 1, 'First blood', 'dealt the first damage'],
    [
      'a close win',
      [seat(0, { lowest_life: 2 }), seat(1)],
      0,
      'Closest call',
      'down to 2 life, and still won',
    ],
    [
      'a favourite target',
      [
        seat(0),
        seat(
          1,
          {},
          {
            against: [
              { seat: 0, attacks: 9, damage: 9, removal: 0 },
              { seat: 2, attacks: 1, damage: 1, removal: 0 },
            ],
          },
        ),
        seat(2),
      ],
      1,
      'Had a favourite',
      '9 of 10 attackers went to Ana',
    ],
  ] as [string, SeatStats[], number, string, string][])('%s', (_, seats, winner, title, text) => {
    expect(awardsOf(game(...seats))).toEqual([expect.objectContaining({ seat: winner, title, text })])
  })

  it.each([
    ['hurt long after the others', [3, 14, 5], 1, 'nobody hit them before turn 14'],
    ['never hurt', [3, undefined, 5], 1, 'nobody ever hit them'],
    ['hurt early like everybody', [3, 8, 5], null, ''],
    ['two hurt last together', [3, 14, 14], null, ''],
  ])('%s', (_, turns, winner, text) => {
    const seats = turns.map((hurt_on_turn, index) => seat(index, { turns: 5 }, { hurt_on_turn }))
    const awards = awardsOf({ ...game(...seats), turns: 20 })
    expect(awards).toEqual(
      winner === null ? [] : [{ id: 'untouched', title: 'Untouched', seat: winner, text }],
    )
  })

  it('names the card behind the biggest hit, and tells nothing of an account that hides its numbers', () => {
    const hit = seat(0, { biggest_hit: 23 }, { hit_card: { name: 'Craterhoof Behemoth' } })
    expect(awardsOf(game(hit, seat(1)))[0]?.text).toBe('23 with Craterhoof Behemoth')
    const hidden = seat(1, {}, { hurt_on_turn: undefined })
    expect(awardsOf({ ...game(seat(0, { turns: 5 }, { hurt_on_turn: 2 }), hidden), turns: 30 })).toEqual([])
  })

  it.each([
    ['a close loss', [seat(0), seat(1, { lowest_life: 1 })]],
    [
      'the only opponent',
      [seat(0, {}, { against: [{ seat: 1, attacks: 20, damage: 1, removal: 0 }] }), seat(1)],
    ],
    ['a bot ahead of everybody', [seat(0, { tokens: 6 }), seat(1, { tokens: 30 }, { bot: true })]],
    ['the first damage of a bot', [seat(0), seat(1, { first_blood: 1 }, { bot: true })]],
  ])('%s gives none', (_, seats) => expect(awardsOf(game(...seats))).toEqual([]))
})

describe('the awards together', () => {
  it('keep their rules over many games', () => {
    // A small generator with a fixed start, so a failing game can be made again.
    let state = 7
    const next = (most: number): number => {
      state = (state * 48_271) % 2_147_483_647
      return state % most
    }
    let full = 0
    for (let round = 0; round < 500; round += 1) {
      const seats = Array.from({ length: 2 + next(3) }, (_, index) =>
        seat(index, Object.fromEntries(AWARDS.map((rule) => [rule.key, next(rule.least * 3)])) as Values, {
          bot: next(4) === 0,
        }),
      )
      const awards = awardsOf(game(...seats))
      const people = seats.filter((one) => !one.bot)
      expect(awards.length, `game ${round}`).toBeLessThanOrEqual(Math.min(MAX_AWARDS, people.length))
      expect(new Set(awards.map((award) => award.seat)).size).toBe(awards.length)
      expect(new Set(awards.map((award) => award.id)).size).toBe(awards.length)
      for (const award of awards) expect(seats[award.seat]?.bot).toBe(false)
      if (awards.length === MAX_AWARDS) full += 1
    }
    expect(full).toBeGreaterThan(50)
  })
})
