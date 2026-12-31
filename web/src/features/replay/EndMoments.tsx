/** The best moments of the game that just ended, on its end screen: a press shows one in the replay. */
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { PlayIcon } from 'lucide-react'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import type { Fetch } from '@/net/api'
import { listCache } from '@/net/listCache'
import { loadReplayHead } from '@/net/replays'
import type { PlayerId, ReplayHead, ReplayMoment, Teams } from '@/protocol/generated'
import { isKnownKind } from './momentKinds'
import { MOMENT_ICON, momentText, winnerText } from './momentWords'
import { momentSearch } from './place'

/** The server makes a replay after the game ends: waits before each new try while it has none. */
export const TRIES_MS: readonly number[] = [1000, 2000, 4000, 8000]
/** How many moments the end screen offers. */
export const MOST_AT_THE_END = 3

/** The strongest moments, in the order they happened; the end, which everybody just saw, only where little else is. */
export function bestMoments(moments: readonly ReplayMoment[]): ReplayMoment[] {
  const known = moments.filter((one) => isKnownKind(one.kind))
  const worth = (one: ReplayMoment): number => (one.kind === 'End' ? -1 : one.weight)
  return known
    .toSorted((one, other) => worth(other) - worth(one))
    .slice(0, MOST_AT_THE_END)
    .filter((one, place) => one.kind !== 'End' || place < 2)
    .toSorted((one, other) => one.to - other.to)
}

interface EndMomentsProps {
  game: string
  teams: Teams | null
  nameOf: (seat: PlayerId) => string
  fetch?: Fetch
  tries?: readonly number[]
}

// Positioned, so the words for a screen reader inside it scroll with it and never widen the page.
const ROW =
  'relative flex h-full items-stretch gap-2 overflow-x-auto overscroll-x-contain [scrollbar-width:none] sm:grid sm:auto-cols-fr sm:grid-flow-col sm:gap-3'

export function EndMoments({ game, teams, nameOf, fetch, tries = TRIES_MS }: EndMomentsProps) {
  const account = useAuth((state) => state.user?.id ?? '')
  const query = useQuery(
    {
      queryKey: ['replay-head', account, game],
      queryFn: async ({ signal }): Promise<ReplayHead> => {
        const head = await loadReplayHead(game, fetch, signal)
        if (head === null) throw new Error('no head yet')
        return head
      },
      retry: (failed) => failed < tries.length,
      retryDelay: (failed) => tries[failed] ?? 0,
      staleTime: Infinity,
    },
    listCache,
  )
  if (query.isPending) {
    return (
      <div role="status" className={ROW}>
        <span className="sr-only">Looking for the best moments…</span>
        <Skeleton className="h-full w-56 sm:w-auto" />
        <Skeleton className="h-full w-56 sm:w-auto" />
      </div>
    )
  }
  const best = query.isError ? [] : bestMoments(query.data.moments)
  // The button that opens the replay stands below in any case.
  if (query.isError || best.length === 0) return null
  const { result } = query.data
  const names = { seat: nameOf, winner: winnerText(result, teams, nameOf), result }
  return (
    <ul aria-label="Best moments of this game" className={ROW}>
      {best.map((moment) => {
        const Icon = MOMENT_ICON[moment.kind]
        return (
          <li key={`${moment.kind}-${moment.to}`} className="flex max-w-full min-w-0 shrink-0">
            <Link
              to="/replay/$gameId"
              params={{ gameId: game }}
              search={momentSearch(moment)}
              className="flex min-w-0 flex-1 items-center gap-2 rounded-lg border bg-card px-3 text-sm leading-tight font-medium hover:bg-accent focus-visible:-outline-offset-2"
            >
              <Icon aria-hidden="true" className="size-4 shrink-0 text-primary" />
              <span className="line-clamp-2 min-w-0 flex-1 wrap-anywhere">{momentText(moment, names)}</span>
              <PlayIcon aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
              <span className="sr-only">, watch it</span>
            </Link>
          </li>
        )
      })}
    </ul>
  )
}
