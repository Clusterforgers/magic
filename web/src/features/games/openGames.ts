/** The games of an account that wait for it, and how many there were, so a page can keep their place while it asks. */
import type { KeyValueStore } from '@/lib/invites'
import type { MyGame } from '@/protocol/generated'

/** The most links the Play page draws; My games has the rest. */
export const SHOWN_OPEN_GAMES = 2

const KEY = 'magic.openGames'

function localStore(): KeyValueStore | null {
  try {
    return window.localStorage
  } catch {
    return null
  }
}

/** The games that run or are in their lobby, in the order they came. */
export const openGames = (games: readonly MyGame[]): MyGame[] =>
  games.filter((game) => game.status === 'running' || game.status === 'lobby')

/** Notes how many games waited at the last answer; a browser that refuses is ignored. */
export function rememberOpenGames(count: number, store: KeyValueStore | null = localStore()): void {
  try {
    store?.setItem(KEY, String(count))
  } catch {
    // The links then push the page down as they arrive.
  }
}

/** How many games waited at the last answer: 0 when none was kept or it cannot be read. */
export function rememberedOpenGames(store: KeyValueStore | null = localStore()): number {
  try {
    const count = Number(store?.getItem(KEY) ?? 0)
    return Number.isInteger(count) && count > 0 ? count : 0
  } catch {
    return 0
  }
}
