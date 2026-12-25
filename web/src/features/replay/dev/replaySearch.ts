import { parseReplaySearch } from '../place'
import type { ReplaySearch } from '../place'

/** What `/dev/replay` loads. */
export const DEV_VIEWS = ['game', 'loading', 'missing', 'signed-out', 'offline', 'broken'] as const

/** A replay, one that never arrives, no replay (404), a visitor not signed in (401), no connection, a body the page cannot read. */
export type DevView = (typeof DEV_VIEWS)[number]

/** The replays the `game` view can load. */
export const DEV_GAMES = ['duel', 'commander', 'long', 'short', 'rebuilt', 'cut', 'old'] as const

/**
 * The start of a duel and a four-seat Commander board, both without a head; a long game of four seats with many moments,
 * a short duel, the long game rebuilt after it was played, cut short, and as an older server sends it (no head).
 */
export type DevGame = (typeof DEV_GAMES)[number]

/**
 * The address parameters of `/dev/replay`, those of a replay (`place.ts`) among them, read leniently: whatever makes no
 * sense is ignored.
 */
export interface DevReplaySearch extends Omit<ReplaySearch, 'step'> {
  /** What the load does; `game` when missing or wrong. */
  view: DevView
  /** Which replay; `duel` when missing or wrong. */
  game: DevGame
  /** The step the table opens at: a number from 0, or `last`; the first when missing or wrong. */
  step: number | 'last'
}

const stepOf = (value: unknown): number | 'last' => {
  if (value === 'last') return 'last'
  const number = typeof value === 'number' ? value : typeof value === 'string' ? Number(value) : NaN
  return Number.isInteger(number) && number >= 0 ? number : 0
}

/** Reads `?view=`, `?game=` and `?step=`; the router has already parsed the query string. */
export function parseDevReplaySearch(search: Record<string, unknown>): DevReplaySearch {
  const { seat, play, moment, by } = parseReplaySearch(search)
  return {
    view: DEV_VIEWS.find((name) => name === search.view) ?? 'game',
    game: DEV_GAMES.find((name) => name === search.game) ?? 'duel',
    step: stepOf(search.step),
    seat,
    play,
    moment,
    by,
  }
}
