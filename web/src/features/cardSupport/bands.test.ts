// Goal: the trend and the popularity table count every card in exactly one group, the bands stack to the whole at every snapshot and lie in time, and a single snapshot fills the chart.
import { describe, expect, it } from 'vitest'
import type { SupportPoint, SupportStates } from '@/protocol/generated'
import { BANDS, cardsIn, trendOf } from './bands'
import { STATE_ORDER } from './looks'

const NONE: SupportStates = {
  verified: 0,
  read: 0,
  unverified: 0,
  waiting: 0,
  partial: 0,
  manual: 0,
  other: 0,
}

const point = (day: number, states: Partial<SupportStates>): SupportPoint => {
  const all = { ...NONE, ...states }
  const automatic = all.verified + all.read + all.unverified
  return {
    taken_at: `2026-11-${String(day).padStart(2, '0')}T04:00:00Z`,
    release: null,
    cards: automatic + all.waiting + all.partial + all.manual + all.other,
    automatic,
    states: all,
  }
}

/** The corners of a `clip-path` polygon. */
const corners = (clip: string): [number, number][] =>
  [...clip.matchAll(/(-?[\d.]+)% (-?[\d.]+)%/g)].map((m) => [Number(m[1]), Number(m[2])])

describe('the groups', () => {
  it('hold every state once', () => {
    expect(BANDS.flatMap((band) => band.states).sort()).toEqual([...STATE_ORDER].sort())
  })

  it.each(STATE_ORDER)('count a card that is %s in one of them', (state) => {
    const states = { ...NONE, [state]: 3 }
    expect(BANDS.map((band) => cardsIn(band, states)).filter((cards) => cards > 0)).toEqual([3])
  })
})

describe('the trend', () => {
  const history = [
    point(1, { verified: 50, read: 20, unverified: 20, manual: 10 }),
    point(2, { verified: 60, read: 20, unverified: 20 }),
    point(11, { verified: 90, read: 4, unverified: 3, waiting: 1, partial: 1, other: 1 }),
  ]

  it('spreads the snapshots by time', () => {
    expect(trendOf(history).points.map(({ x }) => Math.round(x))).toEqual([0, 10, 100])
  })

  it('stacks the bands without a gap from the bottom to the top', () => {
    const { shapes } = trendOf(history)
    const uppers = shapes.map(({ clip }) => corners(clip).slice(0, 3))
    const lowers = shapes.map(({ clip }) => corners(clip).slice(3).reverse())
    expect(uppers[0]?.map(([, y]) => y)).toEqual([50, 40, 10])
    expect(lowers[0]?.every(([, y]) => y === 100)).toBe(true)
    for (let at = 1; at < shapes.length; at += 1) expect(lowers[at]).toEqual(uppers[at - 1])
    expect(uppers[uppers.length - 1]?.every(([, y]) => y === 0)).toBe(true)
  })

  it('fills the width with a single snapshot', () => {
    const { points, shapes } = trendOf([point(1, { verified: 1, read: 1 })])
    expect(points.map(({ x }) => x)).toEqual([50])
    expect(corners(shapes[0]?.clip ?? '').map(([x]) => x)).toEqual([0, 100, 100, 0])
  })

  it('draws nothing without a snapshot', () => {
    expect(trendOf([]).points).toEqual([])
  })
})
