import { useMutation, useQuery } from '@tanstack/react-query'
import { Switch } from '@/components/ui/switch'
import { useAuth } from '@/features/auth/context'
import { listCache } from '@/net/listCache'
import { watchingApi } from '@/net/watching'
import type { WatchingApi } from '@/net/watching'

/** The "Spectators" section of the settings page: whether spectators see the account's hand in a new game. */
export function ShowHandSetting({ api = watchingApi }: { api?: WatchingApi }) {
  const account = useAuth((state) => state.user?.id ?? '')
  const queryKey = ['watching', account]
  const query = useQuery({ queryKey, queryFn: () => api.shown() }, listCache)
  const change = useMutation(
    {
      mutationFn: (on: boolean) => api.show(on),
      onSuccess: (stored) => listCache.setQueryData(queryKey, stored),
    },
    listCache,
  )
  const failed = change.error ?? query.error
  const shown = change.isPending ? change.variables : query.data
  return (
    <section className="grid gap-3" aria-labelledby="spectators-heading">
      <h2 id="spectators-heading" className="text-lg font-semibold">
        Spectators
      </h2>
      <label className="flex items-center justify-between gap-4 text-sm">
        <span>
          Spectators see my hand. They see {shown === false ? 'card backs' : 'your cards'} in every new game.
          You can change it in each game too.
        </span>
        <Switch
          data-slot="show-hand-setting"
          checked={shown ?? true}
          disabled={shown === undefined || change.isPending}
          onCheckedChange={(next) => change.mutate(next)}
        />
      </label>
      {failed === null ? null : (
        <p role="alert" className="text-sm text-destructive">
          {query.data === undefined ? 'Could not read this choice. ' : 'Could not save this choice. '}
          {failed.message}
        </p>
      )}
    </section>
  )
}
