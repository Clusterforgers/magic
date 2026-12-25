/** What `/dev/games` lists. */
export const DEV_VIEWS = ['list', 'many', 'empty', 'loading', 'error'] as const

/** One game of every kind, three hundred, none yet, a list that never arrives, a failed list. */
export type DevView = (typeof DEV_VIEWS)[number]

/** The address parameters of `/dev/games`, read leniently: whatever makes no sense is ignored. */
export interface DevGamesSearch {
  /** What the list shows; `list` when missing or wrong. */
  view: DevView
}

/** Reads `?view=`; the router has already parsed the query string. */
export function parseDevGamesSearch(search: Record<string, unknown>): DevGamesSearch {
  return { view: DEV_VIEWS.find((name) => name === search.view) ?? 'list' }
}
