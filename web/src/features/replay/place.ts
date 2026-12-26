/** The place in a replay an address holds: the step, the seat it is seen from and what plays (`docs/replays.md`, Watching). */
import type { MomentKind, PlayerId, ReplayMoment } from '@/protocol/generated'
import { isKnownKind } from './momentWords'

/** What an address starts by itself: the highlights, or the one moment at its step. */
export type PlaceShow = 'highlights' | 'moment'

/** The search of `/replay/$gameId`. Every part may be missing. */
export interface ReplaySearch {
  /** The step, counted from 1 as the page counts. */
  step?: number | undefined
  /** The seat the game is seen from, or `table`: from none, every hand face down. */
  seat?: PlayerId | 'table' | undefined
  play?: PlaceShow | undefined
  /** A moment by its kind, for who knows no step: a record of the stats. */
  moment?: MomentKind | undefined
  /** Whose moment, by name. */
  by?: string | undefined
}

const whole = (value: unknown, least: number): number | undefined => {
  const number = typeof value === 'number' ? value : typeof value === 'string' ? Number(value) : Number.NaN
  return value !== '' && Number.isSafeInteger(number) && number >= least ? number : undefined
}

/** Reads the search leniently: what makes no sense is left out. */
export function parseReplaySearch(search: Record<string, unknown>): ReplaySearch {
  const { moment, by, play } = search
  return {
    step: whole(search.step, 1),
    seat: search.seat === 'table' ? 'table' : whole(search.seat, 0),
    play: play === 'highlights' || play === 'moment' ? play : undefined,
    moment: typeof moment === 'string' && isKnownKind(moment) ? moment : undefined,
    by: typeof by === 'string' || typeof by === 'number' ? String(by) : undefined,
  }
}

/** The address of a place in the replay of `game`, as a path of this site. */
export function replayPath(game: string, { step, seat, play, moment, by }: ReplaySearch): string {
  const query = Object.entries({ step, seat, play, moment, by })
    .filter(([, value]) => value !== undefined)
    .map(([key, value]) => `${key}=${encodeURIComponent(value ?? '')}`)
    .join('&')
  return `/replay/${encodeURIComponent(game)}${query === '' ? '' : `?${query}`}`
}

/** The search that shows `moment`, seen from `seat`. */
export const momentSearch = (
  moment: Pick<ReplayMoment, 'to'>,
  seat?: ReplaySearch['seat'],
): ReplaySearch => ({
  step: moment.to + 1,
  seat,
  play: 'moment',
})

/** What a kind asked for may have become: the hit that ended the game or knocked somebody out is told as that. */
const ALSO: Partial<Record<MomentKind, readonly MomentKind[]>> = {
  BigHit: ['Knockout', 'End'],
  CloseCall: ['Comeback'],
}

/**
 * The moment an address asks for by kind and name, the best where several fit; undefined when there is none. A
 * name nobody had at that table is not asked for.
 */
export function askedMoment(
  moments: readonly ReplayMoment[],
  names: readonly string[],
  { moment, by }: ReplaySearch,
): ReplayMoment | undefined {
  if (moment === undefined) return undefined
  const kinds = [moment, ...(ALSO[moment] ?? [])]
  const seat = by === undefined ? -1 : names.findIndex((name) => name.toLowerCase() === by.toLowerCase())
  const fits = moments.filter((one) => kinds.includes(one.kind) && (seat < 0 || one.seat === seat))
  // Of hits the greatest, of narrow escapes the narrowest.
  const worth = ({ amount }: ReplayMoment): number => (moment === 'CloseCall' ? -1 : 1) * (amount ?? 0)
  return fits.toSorted((one, other) => worth(other) - worth(one))[0]
}
