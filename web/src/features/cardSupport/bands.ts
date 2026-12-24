/** The four groups a card can be in, as the trend and the popularity table count them: how sure its rules are, or by hand. */
import type { SupportPoint, SupportStates } from '@/protocol/generated'
import { LOOKS } from './looks'
import type { StateKey } from './looks'

/** One group: its word, the states it holds and the fill of its band, bar part and swatch. */
export interface Band {
  key: 'verified' | 'read' | 'unverified' | 'byHand'
  word: string
  states: readonly StateKey[]
  fill: string
}

/** The groups from the surest to the least; the cards that do not play automatically are one. */
export const BANDS: readonly Band[] = [
  { key: 'verified', word: LOOKS.verified.word, states: ['verified'], fill: LOOKS.verified.segment },
  { key: 'read', word: LOOKS.read.word, states: ['read'], fill: LOOKS.read.segment },
  { key: 'unverified', word: LOOKS.unverified.word, states: ['unverified'], fill: LOOKS.unverified.segment },
  {
    key: 'byHand',
    word: 'By hand',
    states: ['waiting', 'partial', 'manual', 'other'],
    fill: LOOKS.manual.segment,
  },
]

/** How many cards of `states` are in `band`. */
export const cardsIn = (band: Band, states: SupportStates): number =>
  band.states.reduce((sum, state) => sum + states[state], 0)

/** The corners of one group's band, in percent of the chart's box. */
export interface BandShape {
  band: Band
  /** Its upper edge over time, as `x,y` pairs. */
  edge: string
  /** The band as a CSS `clip-path`. */
  clip: string
}

/** The trend as bands stacked from the bottom, with each snapshot's place in time. */
export interface Trend {
  points: { x: number; point: SupportPoint }[]
  shapes: BandShape[]
}

/** The trend of `history`, the oldest first: time from 0 to 100, the groups stacked from 100 (bottom) to 0; one snapshot fills the width. */
export function trendOf(history: readonly SupportPoint[]): Trend {
  const times = history.map((point) => Date.parse(point.taken_at))
  const first = times[0] ?? 0
  const span = (times[times.length - 1] ?? 0) - first
  const points = history.map((point, at) => ({
    x: span > 0 ? (((times[at] ?? first) - first) / span) * 100 : 50,
    point,
  }))
  const only = points[0]
  const drawn = span > 0 || only === undefined ? points : [0, 100].map((x) => ({ ...only, x }))
  let below = drawn.map(() => 0)
  const shapes = BANDS.map((band) => {
    const above = drawn.map(
      ({ point }, at) => (below[at] ?? 0) + (cardsIn(band, point.states) / Math.max(1, point.cards)) * 100,
    )
    const corners = (tops: number[]): [number, number][] =>
      drawn.map(({ x }, at) => [x, 100 - Math.min(100, tops[at] ?? 0)])
    const upper = corners(above)
    const around = [...upper, ...corners(below).reverse()]
    below = above
    return {
      band,
      edge: upper.map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`).join(' '),
      clip: `polygon(${around.map(([x, y]) => `${x.toFixed(2)}% ${y.toFixed(2)}%`).join(', ')})`,
    }
  })
  return { points, shapes }
}
