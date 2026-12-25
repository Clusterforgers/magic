/**
 * The last game this tab finished with other people, kept in `sessionStorage` so the front page and the replay can
 * offer the same table again, to a guest too. It holds the seat's token, as the address of the game does. Every access
 * can fail (blocked storage, private windows) and the app works without it.
 */
import type { KeyValueStore } from '@/lib/invites'
import { isCount, isListOf, isRecord, isText } from '@/net/check'

/** A finished game and this tab's seat in it. */
export interface LastTable {
  game: string
  /** The seat's token; left out for a seat that opens through the signed-in session. */
  token?: string
  /** What the others at the table are called, in seat order. */
  others: string[]
  /** When the game was over here, in milliseconds. */
  at: number
}

const KEY = 'magic.lastTable'

/** How long the front page offers the table again: an evening's break, not next week's visit. */
export const LAST_TABLE_MS = 2 * 60 * 60 * 1000

function sessionStore(): KeyValueStore | null {
  try {
    return window.sessionStorage
  } catch {
    return null
  }
}

/** Remembers the table of the game that just ended; a browser that refuses is ignored. */
export function saveLastTable(table: LastTable, store: KeyValueStore | null = sessionStore()): void {
  try {
    store?.setItem(KEY, JSON.stringify(table))
  } catch {
    // The end screen still offers the table; only the other pages do not.
  }
}

/** Forgets it: another game began in this tab. */
export function forgetLastTable(store: KeyValueStore | null = sessionStore()): void {
  try {
    store?.setItem(KEY, '')
  } catch {
    // It runs out by itself.
  }
}

/** The remembered table while it is fresh; null when there is none or it cannot be read. */
export function loadLastTable(
  now: number = Date.now(),
  store: KeyValueStore | null = sessionStore(),
): LastTable | null {
  try {
    const value: unknown = JSON.parse(store?.getItem(KEY) ?? 'null')
    if (!isRecord(value) || !isText(value.game) || value.game === '' || !isListOf(value.others, isText))
      return null
    if (!isCount(value.at) || now - value.at > LAST_TABLE_MS) return null
    const { game, others, at, token } = value
    return isText(token) ? { game, others, at, token } : { game, others, at }
  } catch {
    return null
  }
}
