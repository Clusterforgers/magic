/** The side a spectator last chose in a game, kept for the tab: a reload or a reconnect watches from there again. */
import type { WatchSide } from '@/protocol/generated'

const key = (game: string): string => `magic.watch.${game}`

/** What the spectator last chose in `game`; undefined before a choice, or where the tab keeps nothing. */
export function savedWatchSide(game: string): WatchSide | undefined {
  try {
    const text = sessionStorage.getItem(key(game))
    if (text === 'table') return 'Table'
    return text !== null && /^\d+$/.test(text) ? { Player: Number(text) } : undefined
  } catch {
    return undefined
  }
}

/** Keeps the choice of `side` in `game`. */
export function saveWatchSide(game: string, side: WatchSide): void {
  try {
    sessionStorage.setItem(key(game), side === 'Table' ? 'table' : String(side.Player))
  } catch {
    // A tab that keeps nothing starts from the first side again.
  }
}
