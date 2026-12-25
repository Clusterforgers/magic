// Goal: the time line's plain data: turns and lives are read from the steps where a server sends no head and leave out moments the page does not know, a turn's step leads to its neighbours, the highlights play every moment once with a lead-in and a pause and nothing between them, and a card's next action skips taps and mana.
import { describe, expect, it } from 'vitest'
import type { ReplayHead, ReplayMoment } from '@/protocol/generated'
import { loadFilm } from './dev/films'
import { duelReplay } from './dev/fixture'
import {
  ARRIVE_MS,
  HOLD_MS,
  LEAD_MS,
  firstOf,
  momentAt,
  momentBeside,
  nextOf,
  stretchesOf,
} from './highlights'
import { nextAction } from './nextAction'
import { bandsOf, lifePath, lifeTop, livesAt, outlineOf, turnAt, turnStep } from './outline'

const LAST = 99
const at = (from: number, to: number): ReplayMoment => ({
  kind: 'BigHit',
  from,
  to,
  seat: 0,
  against: null,
  amount: 5,
  card: null,
  on: null,
  weight: 40,
})

describe('the outline', () => {
  it('is read from the steps without a head', () => {
    const { steps, total } = duelReplay()
    const outline = outlineOf(null, steps, total)
    expect(outline.moments).toEqual([])
    expect(outline.turns.map((turn) => turn.turn)).toEqual([1, 2, 3])
    for (const { step, turn, seat } of outline.turns) {
      expect(steps[step]?.table.turn).toMatchObject({ number: turn, active: seat })
    }
    expect(livesAt(outline.life, total)).toEqual(steps.at(-1)?.table.players.map((player) => player.life))
  })

  it('is the server’s head, in order and without kinds or steps the page cannot show', () => {
    const head: ReplayHead = {
      seat: 0,
      names: ['Ada', 'Bo'],
      result: null,
      total: 100,
      turns: [{ turn: 1, seat: 0, step: 3 }],
      life: [[{ step: 0, life: 20 }]],
      moments: [at(50, 52), { ...at(1, 2), kind: 'Miracle' as never }, at(10, 11), at(100, 120)],
      source: 'Rebuilt',
      cut_short: 'why',
    }
    const outline = outlineOf(head, [], 100)
    expect(outline.moments.map((one) => one.to)).toEqual([11, 52])
    expect(outline).toMatchObject({ rebuilt: true, cutShort: 'why', total: 100 })
  })

  const turns = [3, 10, 20].map((step, turn) => ({ turn: turn + 1, seat: turn % 2, step }))
  it.each([
    [0, 0, 3],
    [3, 0, 10],
    [5, 3, 10],
    [10, 3, 20],
    [11, 10, 20],
    [25, 20, LAST],
  ])('from step %i a turn back is %i and a turn on is %i', (step, back, on) => {
    expect(turnStep(turns, step, -1, LAST)).toBe(back)
    expect(turnStep(turns, step, 1, LAST)).toBe(on)
  })

  it('draws every turn as a band up to the next and every life as a line within the height', () => {
    expect(bandsOf({ turns, total: 100 }).map(({ from, to }) => [from, to])).toEqual([
      [3, 10],
      [10, 20],
      [20, 100],
    ])
    expect(turnAt(turns, 2)).toBeUndefined()
    const line = [
      { step: 0, life: 20 },
      { step: 9, life: 10 },
      { step: 12, life: -3 },
    ]
    expect(lifeTop([line])).toBe(20)
    expect(
      lifeTop([
        line,
        [
          { step: 0, life: 20 },
          { step: 1, life: 900 },
        ],
      ]),
    ).toBe(25)
    expect(lifePath(line, 20, 99)).toBe('M0 0H9V50H12V100H99')
    expect(lifePath([], 20, 99)).toBe('')
  })
})

/** Every step the highlights show from `step` on, with how long. */
function played(moments: ReplayMoment[], step: number): [number, number][] {
  const stretches = stretchesOf(moments, LAST)
  const shown: [number, number][] = []
  let now: number | null = firstOf(stretches, step)
  while (now !== null && shown.length <= LAST) {
    const next = nextOf(stretches, now)
    shown.push([now, next.after])
    now = next.to
  }
  return shown
}

describe('the highlights', () => {
  it.each<[string, ReplayMoment[], number, [number, number][]]>([
    [
      'a lead-in before each',
      [at(5, 6), at(20, 20)],
      0,
      [
        [4, ARRIVE_MS],
        [5, LEAD_MS],
        [6, HOLD_MS],
        [19, ARRIVE_MS],
        [20, HOLD_MS],
      ],
    ],
    [
      'moments that touch as one',
      [at(5, 6), at(7, 8)],
      0,
      [
        [4, ARRIVE_MS],
        [5, LEAD_MS],
        [6, HOLD_MS],
        [7, LEAD_MS],
        [8, HOLD_MS],
      ],
    ],
    [
      'on from the middle',
      [at(5, 6), at(20, 20)],
      12,
      [
        [19, ARRIVE_MS],
        [20, HOLD_MS],
      ],
    ],
    [
      'again from the first after the last',
      [at(5, 5)],
      60,
      [
        [4, ARRIVE_MS],
        [5, HOLD_MS],
      ],
    ],
    [
      'one at the very start and one past the end',
      [at(0, 0), at(98, 120)],
      0,
      [
        [97, ARRIVE_MS],
        [98, LEAD_MS],
        [99, HOLD_MS],
      ],
    ],
  ])('play %s', (_, moments, step, want) => expect(played(moments, step)).toEqual(want))

  it('stand still without a moment', () => {
    expect(firstOf([], 7)).toBe(7)
    expect(nextOf([], 7).to).toBeNull()
  })

  it('know the moment a step shows and those beside it', () => {
    const [one, two] = [at(5, 6), at(20, 22)]
    const all = [one, two]
    expect([3, 4, 6, 7, 19, 22, 23].map((step) => momentAt(all, step, LAST))).toEqual([
      undefined,
      one,
      one,
      undefined,
      two,
      two,
      undefined,
    ])
    expect(momentBeside(all, 5, 1, LAST)).toBe(two)
    expect(momentBeside(all, 5, -1, LAST)).toBeUndefined()
    expect(momentBeside(all, 50, -1, LAST)).toBe(two)
  })
})

describe('the next action of a card', () => {
  it('follows a card of a recorded game from step to step, each naming it', async () => {
    const { steps } = (await loadFilm('short')).replay
    const casts = steps.flatMap(({ events }, step) =>
      events.flatMap((event) => {
        const said = typeof event === 'object' && 'Public' in event ? event.Public : null
        return said !== null && typeof said === 'object' && 'SpellCast' in said
          ? [{ step, card: said.SpellCast.object }]
          : []
      }),
    )
    const [first] = casts
    if (first === undefined) throw new Error('no spell is cast')
    const { step: cast, card } = first
    expect(nextAction(steps, card, cast - 1)).toBe(cast)
    let now: number | null = cast
    const acts: number[] = []
    while (now !== null) {
      acts.push(now)
      now = nextAction(steps, card, now)
    }
    expect(acts.length).toBeGreaterThan(1)
    for (const act of acts) expect(JSON.stringify(steps[act])).toContain(String(card))
  })

  it('is none for a card that never acts', () => {
    expect(nextAction(duelReplay().steps, 999_999, 0)).toBeNull()
  })
})
