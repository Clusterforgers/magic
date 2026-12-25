import { createFileRoute } from '@tanstack/react-router'
import { PlayerPage } from '@/features/stats/PlayerPage'
import type { StatsGames } from '@/protocol/generated'

// The trailing underscore keeps this route out of `stats.tsx`, which is a page of its own and has no outlet.
export const Route = createFileRoute('/stats_/$playerId')({
  validateSearch: (search: Record<string, unknown>): { games?: Exclude<StatsGames, 'people'> } =>
    search.games === 'bots' || search.games === 'delves' ? { games: search.games } : {},
  component: function PlayerRoute() {
    const { playerId } = Route.useParams()
    const { games } = Route.useSearch()
    return <PlayerPage key={playerId} user={playerId} kind={games} />
  },
})
