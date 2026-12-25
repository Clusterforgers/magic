import { useMutation, useQuery } from '@tanstack/react-query'
import { Switch } from '@/components/ui/switch'
import { useAuth } from '@/features/auth/context'
import { listCache } from '@/net/listCache'
import { describeStatsError, statsApi } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import { statsKey } from './statsKey'

/** The "Stats" section of the settings page: whether the people an account has played with see its numbers. */
export function StatsSharing({ api = statsApi }: { api?: Pick<StatsApi, 'sharing' | 'share'> }) {
  const account = useAuth((state) => state.user?.id ?? '')
  const queryKey = statsKey(account, 'sharing')
  const query = useQuery({ queryKey, queryFn: () => api.sharing() }, listCache)
  const change = useMutation(
    {
      mutationFn: (show: boolean) => api.share(show),
      onSuccess: (stored) => listCache.setQueryData(queryKey, stored),
    },
    listCache,
  )
  const failed = change.error ?? query.error
  const show = change.isPending ? change.variables : query.data?.show
  return (
    <section className="grid gap-3" aria-labelledby="stats-heading">
      <h2 id="stats-heading" className="text-lg font-semibold">
        Stats
      </h2>
      <label className="flex items-center justify-between gap-4 text-sm">
        <span>
          Show my stats to people I have played with. Off, you still see your own, and nobody else finds you
          on theirs.
        </span>
        <Switch
          data-slot="stats-sharing"
          checked={show ?? true}
          disabled={show === undefined || change.isPending}
          onCheckedChange={(next) => change.mutate(next)}
        />
      </label>
      {failed === null ? null : (
        <p role="alert" className="text-sm text-destructive">
          {query.data === undefined ? 'Could not read this choice. ' : 'Could not save this choice. '}
          {describeStatsError(failed)}
        </p>
      )}
    </section>
  )
}
