import { useQuery } from '@tanstack/react-query'
import { MedalIcon } from 'lucide-react'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { listCache } from '@/net/listCache'
import { StatsError, statsApi } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import { awardsOf, MAX_AWARDS } from './awards'
import { statsKey } from './statsKey'

/** The server counts a game after it ends: waits before each new try while it does not know the game or has not counted it. */
export const TRIES_MS: readonly number[] = [1000, 2000, 4000, 8000]

const LIST = 'grid h-full content-start gap-1 sm:auto-cols-fr sm:grid-flow-col sm:content-stretch sm:gap-3'

/** The awards of the game that just ended, in the room the end screen keeps for them: a line each on a phone. */
export function EndAwards({
  game,
  nameOf,
  token,
  api = statsApi,
  tries = TRIES_MS,
}: {
  game: string
  nameOf: (seat: number) => string
  /** The seat's token, for a player without an account. */
  token?: string
  api?: Pick<StatsApi, 'game'>
  tries?: readonly number[]
}) {
  const account = useAuth((state) => state.user?.id ?? '')
  const query = useQuery(
    {
      queryKey: statsKey(account, 'game', game),
      queryFn: () => api.game(game, token),
      retry: (failed, error) => error instanceof StatsError && error.status === 404 && failed < tries.length,
      retryDelay: (failed) => tries[failed] ?? 0,
      staleTime: Infinity,
    },
    listCache,
  )
  if (query.isPending) {
    return (
      <div role="status" className={LIST}>
        <span className="sr-only">Counting the awards…</span>
        {Array.from({ length: MAX_AWARDS }, (_, index) => (
          <Skeleton key={index} className="h-6 sm:h-full" />
        ))}
      </div>
    )
  }
  if (query.isError) {
    return (
      <p className="text-sm text-muted-foreground">
        {query.error instanceof StatsError && query.error.code === 'not_counted'
          ? `The awards of this game are not counted yet.${token === undefined ? ' They will be on your Stats page.' : ''}`
          : 'The awards of this game could not be read.'}
      </p>
    )
  }
  const awards = awardsOf(query.data)
  if (awards.length === 0) {
    return <p className="text-sm text-muted-foreground">No awards this time: nobody stood out.</p>
  }
  return (
    <ul aria-label="Awards of this game" className={LIST}>
      {awards.map((award) => (
        <li
          key={award.id}
          className="flex min-w-0 items-center gap-2 text-sm sm:gap-3 sm:rounded-lg sm:border sm:px-3"
        >
          <MedalIcon aria-hidden="true" className="size-5 shrink-0 text-primary" />
          <p className="min-w-0 truncate sm:grid">
            <span className="truncate font-semibold">
              {award.title}: {nameOf(award.seat)}
            </span>
            <span className="truncate text-muted-foreground">
              <span className="sm:hidden">, </span>
              {award.text}
            </span>
          </p>
        </li>
      ))}
    </ul>
  )
}
