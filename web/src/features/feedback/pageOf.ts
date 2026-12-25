/** Which page a piece of feedback comes from, read from the route and never from the address, which can hold a key. */
import type { FeedbackPage } from '@/protocol/generated'

const PAGES: ReadonlyArray<readonly [start: string, page: FeedbackPage]> = [
  ['/new', 'create'],
  ['/join', 'lobby'],
  ['/game', 'lobby'],
  ['/watch', 'watching'],
  ['/replay', 'replay'],
  ['/games', 'games'],
  ['/decks/$', 'builder'],
  ['/decks', 'decks'],
  ['/precons', 'precons'],
  ['/read', 'review'],
  ['/review', 'review'],
  ['/support', 'support'],
  ['/stats', 'stats'],
  ['/tournaments', 'tournaments'],
  ['/delves', 'delves'],
  ['/learn', 'learn'],
  ['/login', 'account'],
  ['/register', 'account'],
  ['/settings', 'account'],
  ['/accounts', 'account'],
  ['/admin', 'account'],
  ['/feedback', 'account'],
]

/** The page of a route id (`/decks_/$deckId`); a game's route is its lobby until the table itself says otherwise. */
export function pageOf(routeId: string | undefined): FeedbackPage {
  if (routeId === undefined) return 'other'
  const route = routeId.replaceAll('_', '')
  if (route === '/') return 'play'
  if (route.endsWith('/unvalidated')) return 'decks'
  const found = PAGES.find(
    ([start]) =>
      route === start || route.startsWith(`${start}/`) || (start.endsWith('$') && route.startsWith(start)),
  )
  return found?.[1] ?? 'other'
}
