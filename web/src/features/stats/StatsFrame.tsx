import { useQuery } from '@tanstack/react-query'
import { Link, Navigate, useLocation } from '@tanstack/react-router'
import { ArrowLeftIcon, CircleAlertIcon, ServerOffIcon } from 'lucide-react'
import { useState } from 'react'
import type { ReactNode } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import type { PageWidth } from '@/components/PageShell'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { listCache } from '@/net/listCache'
import { describeStatsError, statsApi } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import { loadCircle } from './model'
import type { Circle } from './model'
import { statsKey } from './statsKey'

/** What every stats page takes: where the numbers come from and the clock their ages are read from. */
export interface StatsPageProps {
  api?: StatsApi
  clock?: () => number
}

/** The way back to the circle from a page under it. */
export function BackToStats() {
  return (
    <Link
      to="/stats"
      className="hit-area relative inline-flex items-center gap-1 justify-self-start text-sm text-muted-foreground underline-offset-4 hover:underline"
    >
      <ArrowLeftIcon aria-hidden="true" className="size-4" />
      Stats
    </Link>
  )
}

/** What stands where numbers could not be read, with a way to ask again. */
export function StatsFailed({
  error,
  busy,
  onRetry,
}: {
  error: unknown
  busy: boolean
  onRetry: () => void
}) {
  return (
    <Alert variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>Could not load the stats</AlertTitle>
      <AlertDescription>{describeStatsError(error)}</AlertDescription>
      <div className="col-start-2 mt-2">
        <Button type="button" loading={busy} onClick={onRetry}>
          Retry
        </Button>
      </div>
    </Alert>
  )
}

/** Sends a visitor to sign in and back to the page they asked for. */
function SignInFirst() {
  const pathname = useLocation({ select: (location) => location.pathname })
  // The page asked for: the address is the sign-in page's while this one leaves.
  const [next] = useState(pathname)
  return (
    <>
      <Navigate to="/login" search={{ next }} replace />
      <p role="status" className="text-sm text-muted-foreground">
        You need to sign in to see your stats. Taking you to the sign-in page…
      </p>
    </>
  )
}

/**
 * The frame of the stats pages: it sends a visitor without a session to sign in and back, reads the circle once for all
 * of them, and draws the waiting and the failed state. A failed reload keeps the numbers it had.
 */
export function StatsFrame({
  api = statsApi,
  width = 'wide',
  children,
}: Pick<StatsPageProps, 'api'> & { width?: PageWidth; children: (circle: Circle) => ReactNode }) {
  const status = useAuth((state) => state.status)
  const account = useAuth((state) => state.user?.id ?? '')
  const query = useQuery(
    {
      queryKey: statsKey(account, 'circle'),
      queryFn: () => loadCircle(api),
      enabled: status === 'signed-in',
    },
    listCache,
  )

  if (status === 'signed-out') {
    return (
      <PageShell width={width}>
        <SignInFirst />
      </PageShell>
    )
  }
  if (status === 'unavailable') {
    return (
      <PageShell width={width}>
        <EmptyState as="h1" icon={ServerOffIcon} title="No stats here">
          This server has no accounts, so it cannot tell who played.
        </EmptyState>
      </PageShell>
    )
  }
  if (query.data !== undefined) {
    return (
      <PageShell width={width} className="grid grid-cols-[minmax(0,1fr)] content-start gap-6 sm:gap-8">
        {children(query.data)}
      </PageShell>
    )
  }
  if (query.isError) {
    return (
      <PageShell width={width} className="grid gap-4">
        <h1 className="text-2xl font-semibold tracking-tight">Stats</h1>
        <StatsFailed error={query.error} busy={query.isFetching} onRetry={() => void query.refetch()} />
      </PageShell>
    )
  }
  return (
    <PageShell width={width}>
      <Loading label="Loading the stats…" className="grid gap-4">
        <Skeleton className="h-8 w-32" />
        <Skeleton className="h-32" />
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {[0, 1, 2, 3].map((card) => (
            <Skeleton key={card} className="h-72" />
          ))}
        </div>
      </Loading>
    </PageShell>
  )
}
