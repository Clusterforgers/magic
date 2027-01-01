/**
 * The seats a guest of this browser took, kept in `localStorage`: a guest has no account that knows them, and a phone
 * drops a tab, so the invite link, the game's address and the Play page lead back to them. The token never leaves this
 * file but for the page that joins with it. A signed-in player's seats are with the account and are not kept here, so
 * signing out leaves nothing behind. Every access can fail and the app works without it.
 */
import { isCount, isListOf, isRecord, isText } from '@/net/check'
import type { KeyValueStore } from './invites'
import type { SeatLink } from './seatLink'

/** One seat this browser may sit down on again. */
export interface KeptSeat extends SeatLink {
  game: string
  /** The join code that led to the game, as the server reads it. */
  code?: string
  /** When the seat was last opened, in milliseconds. */
  at: number
}

const KEY = 'magic.seats'
/** Seats beyond these are the oldest, and go. */
const MOST = 6
/** A seat nobody opened for two days is forgotten. */
export const KEPT_MS = 2 * 24 * 60 * 60 * 1000

function localStore(): KeyValueStore | null {
  try {
    return window.localStorage
  } catch {
    return null
  }
}

const isKept = (value: unknown): value is KeptSeat =>
  isRecord(value) &&
  isText(value.game) &&
  isCount(value.seat) &&
  isText(value.token) &&
  isCount(value.at) &&
  (value.code === undefined || isText(value.code))

/** The seats kept, the one opened last first. */
export function keptSeats(now = Date.now(), store: KeyValueStore | null = localStore()): KeptSeat[] {
  try {
    const value: unknown = JSON.parse(store?.getItem(KEY) ?? '[]')
    return isListOf(value, isKept) ? value.filter((seat) => now - seat.at < KEPT_MS) : []
  } catch {
    return []
  }
}

function write(seats: readonly KeptSeat[], store: KeyValueStore | null): void {
  try {
    store?.setItem(KEY, JSON.stringify(seats.slice(0, MOST)))
  } catch {
    // The seat's own address still opens it.
  }
}

/** Keeps a seat as the last one opened; the code it was first kept with stays. */
export function keepSeat(
  seat: Omit<KeptSeat, 'at'>,
  now = Date.now(),
  store: KeyValueStore | null = localStore(),
): void {
  const seats = keptSeats(now, store)
  const code = seat.code ?? seats.find((one) => one.game === seat.game)?.code
  const kept = { ...seat, ...(code === undefined ? {} : { code }), at: now }
  write([kept, ...seats.filter((one) => one.game !== seat.game)], store)
}

/** The seat of `from` is now `seat` at the next table, so the link of the evening's first game leads there. */
export function moveSeat(from: string, seat: SeatLink & { game: string }): void {
  const before = keptSeatOf(from)
  if (before === null) return
  forgetSeat(from)
  keepSeat({ ...seat, ...(before.code === undefined ? {} : { code: before.code }) })
}

/** Forgets the seat of a game that is gone or took it back. */
export function forgetSeat(game: string, store: KeyValueStore | null = localStore()): void {
  const seats = keptSeats(Date.now(), store)
  const left = seats.filter((one) => one.game !== game)
  if (left.length < seats.length) write(left, store)
}

/** The seat of `game`, or null. */
export const keptSeatOf = (game: string): KeptSeat | null =>
  keptSeats().find((seat) => seat.game === game) ?? null

/** The seat taken with the join code `code` (as `normalizeCode` leaves it), or null. */
export const keptSeatFor = (code: string): KeptSeat | null =>
  keptSeats().find((seat) => seat.code === code) ?? null
