/** Whether the player has answered or closed the notice that somebody watches a game; kept for the tab. */
import { createStore } from 'zustand/vanilla'

const key = (game: string): string => `magic.watched.${game}`

const told = createStore<{ games: ReadonlySet<string> }>(() => ({ games: new Set() }))

/** The games whose notice was answered on this page. */
export const watchedNotices = told

/** Whether the notice of `game` was answered or closed in this tab. */
export function noticeAnswered(game: string, games: ReadonlySet<string>): boolean {
  if (games.has(game)) return true
  try {
    return sessionStorage.getItem(key(game)) !== null
  } catch {
    return false
  }
}

/** Notes the notice of `game` as answered or closed. */
export function answerNotice(game: string): void {
  try {
    sessionStorage.setItem(key(game), '1')
  } catch {
    // Without storage it is answered until the page is loaded again.
  }
  told.setState(({ games }) => ({ games: new Set([...games, game]) }))
}
