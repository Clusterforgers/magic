/** Words, counts, filters and codes for the open-games list; pure, so the page and its tests share them. */
import type { LobbyCommander, LobbyGame, PlayerId } from '@/protocol/generated'

const MINUTE = 60
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

/** "just now", "3 min ago", "2 h ago", "1 d ago": whole units, rounded down. */
export function ageText(seconds: number): string {
  if (seconds < MINUTE) return 'just now'
  if (seconds < HOUR) return `${Math.floor(seconds / MINUTE)} min ago`
  if (seconds < DAY) return `${Math.floor(seconds / HOUR)} h ago`
  return `${Math.floor(seconds / DAY)} d ago`
}

/** How old a row is at `now` (ms): the age the server gave when the rows arrived at `fetchedAt` plus the time since. */
export function ageNow(game: LobbyGame, fetchedAt: number, now: number): number {
  return game.age_secs + Math.max(0, Math.floor((now - fetchedAt) / 1000))
}

/** The format key as a player reads it: "normal" is "Normal", "free-for-all" is "Free for all". */
export function formatName(key: string): string {
  const words = key.replace(/[-_]+/g, ' ').trim()
  return words === '' ? key : `${words.charAt(0).toUpperCase()}${words.slice(1)}`
}

/** "2 of 4". */
export const seatsText = (game: LobbyGame): string => `${game.filled} of ${game.total}`

/** Whether the visitor holds a seat of the game: they open it, never join it, however many seats are taken. */
export const isSeated = (game: LobbyGame): boolean => game.seated === true

/** Whether every seat is taken, so the visitor cannot join: never a game they sit in already. */
export const isFull = (game: LobbyGame): boolean =>
  game.running !== true && !isSeated(game) && game.filled >= game.total

/** The name of a running game's Watch link: "Watch Bo's game". */
export const watchLabel = (game: LobbyGame): string => `Watch ${game.host}'s game`

/** The name of the link into a game the visitor sits in: "Open your seat in Bo's game". */
export const openLabel = (game: LobbyGame): string => `Open your seat in ${game.host}'s game`

/** The name of a row's Join button: "Join Bo's game, 2 of 4 seats". */
export const joinLabel = (game: LobbyGame): string =>
  `Join ${game.host}'s game, ${game.filled} of ${game.total} seats`

/** The count beside the heading, "3" or "2 of 12" while a filter hides some, and the noun a screen reader adds. */
export function openGamesCount(shown: number, all: number): { count: string; noun: string } {
  return {
    count: shown === all ? `${all}` : `${shown} of ${all}`,
    noun: all === 1 ? 'open game' : 'open games',
  }
}

/** The filters above the list: an exact seat count, one format, and whether full games are hidden. */
export interface Filters {
  seats: number | null
  format: string | null
  hideFull: boolean
}

/** No filter set. */
export const NO_FILTERS: Filters = { seats: null, format: null, hideFull: false }

/** The filters appear when the listing holds more rows than this. */
export const FILTERS_ABOVE_ROWS = 8

/** Whether any filter is set. */
export const filtersActive = (filters: Filters): boolean =>
  filters.seats !== null || filters.format !== null || filters.hideFull

/**
 * The rows a filter lets through: the games the visitor sits in first, whatever the filters say, then the others in
 * their order.
 */
export function filterGames(games: readonly LobbyGame[], filters: Filters): LobbyGame[] {
  const others = games.filter(
    (game) =>
      !isSeated(game) &&
      (filters.seats === null || game.total === filters.seats) &&
      (filters.format === null || game.format === filters.format) &&
      !(filters.hideFull && isFull(game)),
  )
  return [...games.filter(isSeated), ...others]
}

/** The seat counts present in the rows, smallest first. */
export const seatOptions = (games: readonly LobbyGame[]): number[] =>
  [...new Set(games.map((game) => game.total))].sort((a, b) => a - b)

/** The formats present in the rows, in alphabetical order. */
export const formatOptions = (games: readonly LobbyGame[]): string[] =>
  [...new Set(games.map((game) => game.format))].sort()

/**
 * The game whose Join should take focus when the one that had it (`gone`) left the list: the nearest row after it,
 * else the nearest before it, preferring a row that can be joined. `null` when no row is left.
 */
export function nextJoin(
  before: readonly LobbyGame[],
  gone: string,
  after: readonly LobbyGame[],
): string | null {
  const at = before.findIndex((row) => row.game === gone)
  const nearest = [...before.slice(at + 1), ...before.slice(0, Math.max(at, 0)).reverse()]
  const left = new Map(after.map((row) => [row.game, row]))
  const rows = nearest.flatMap((row) => left.get(row.game) ?? [])
  return (rows.find((row) => !isFull(row)) ?? rows[0])?.game ?? null
}

// The server's alphabet: capitals and digits without I, O, 0 and 1 (docs/server.md).
const CODE_SYMBOLS = /^[ABCDEFGHJKLMNPQRSTUVWXYZ23456789]{8}$/

/** A typed join code as the server reads it: capitals, with spaces and hyphens taken out. */
export const normalizeCode = (typed: string): string => typed.toUpperCase().replace(/[\s-]/g, '')

/** Whether text (as `normalizeCode` leaves it) can be a join code: 8 symbols of the server's alphabet. */
export const isJoinCode = (code: string): boolean => CODE_SYMBOLS.test(code)

/** One seat's commanders on a game's card: the seat and what it leads (one, or a pair of partners). */
export interface SeatCommanders {
  seat: PlayerId
  commanders: LobbyCommander[]
}

/** A game's commanders grouped by seat, in seat order; none for a game without commanders. */
export function commandersBySeat(game: LobbyGame): SeatCommanders[] {
  const seats = new Map<PlayerId, LobbyCommander[]>()
  for (const commander of game.commanders ?? []) {
    seats.set(commander.seat, [...(seats.get(commander.seat) ?? []), commander])
  }
  return [...seats].sort(([a], [b]) => a - b).map(([seat, commanders]) => ({ seat, commanders }))
}

/** What a seat leads as one phrase: "Atraxa, Praetors' Voice", "Tymna the Weaver and Thrasios, Triton Hero". */
export const commanderNames = (seat: SeatCommanders): string =>
  seat.commanders.map((commander) => commander.name).join(' and ')
