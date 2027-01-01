/** The best moments of a player across their games, each a link to where the replay shows it (docs/replays.md). */
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CirclePlayIcon } from 'lucide-react'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { joinNames } from '@/features/games/format'
import { isKnownKind } from '@/features/replay/momentKinds'
import { MOMENT_ICON, momentText } from '@/features/replay/momentWords'
import { momentSearch } from '@/features/replay/place'
import { timeSince } from '@/lib/timeSince'
import { listCache } from '@/net/listCache'
import type { StatsApi } from '@/net/stats'
import type { BestMoment, StatsGames } from '@/protocol/generated'
import { statsKey } from './statsKey'

interface BestMomentsProps {
  api: StatsApi
  user: string
  kind: StatsGames
  title: string
  now: number
}

/** Who else was at the table, left out where the sentence names the one other already. */
function company({ names, moment }: BestMoment): string {
  const others = names.filter((_, seat) => seat !== moment.seat)
  return others.length === 1 && moment.against !== null ? '' : `With ${joinNames(others)}, `
}

export function BestMoments({ api, user, kind, title, now }: BestMomentsProps) {
  const account = useAuth((state) => state.user?.id ?? '')
  const query = useQuery(
    { queryKey: statsKey(account, 'moments', user, kind), queryFn: () => api.moments(user, kind) },
    listCache,
  )
  const known = query.data?.moments.filter((one) => isKnownKind(one.moment.kind)) ?? []
  // The page stands without them: a server that knows none and a player without any look the same.
  if (query.isError || (query.isSuccess && known.length === 0)) return null
  return (
    <section aria-labelledby="best-title" className="grid grid-cols-[minmax(0,1fr)] content-start gap-3">
      <h2 id="best-title" className="text-lg font-semibold">
        {title}
      </h2>
      {query.isPending ? (
        <Skeleton className="h-48" />
      ) : (
        <ul className="surface grid overflow-hidden sm:grid-cols-2">
          {known.map((one) => {
            const Icon = MOMENT_ICON[one.moment.kind]
            const seat = (of: number): string => one.names[of] ?? `Seat ${of + 1}`
            return (
              <li
                key={`${one.game}-${one.moment.kind}-${one.moment.to}`}
                className="-mr-px -mb-px border-r border-b"
              >
                <Link
                  to="/replay/$gameId"
                  params={{ gameId: one.game }}
                  search={momentSearch(one.moment)}
                  className="flex h-full min-h-14 items-center gap-3 px-4 py-2 text-sm hover:bg-accent focus-visible:-outline-offset-2"
                >
                  <Icon aria-hidden="true" className="size-5 shrink-0 text-primary" />
                  <span className="grid min-w-0 flex-1">
                    <span className="font-semibold">
                      {momentText(one.moment, { seat, winner: null, result: null })}
                    </span>
                    <span className="text-muted-foreground">
                      {company(one)}
                      {timeSince(one.date, now)}
                    </span>
                    <span className="sr-only">Watch the moment</span>
                  </span>
                  <CirclePlayIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
                </Link>
              </li>
            )
          })}
        </ul>
      )}
    </section>
  )
}
