import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { buttonVariants } from '@/components/ui/button'
import type { TableOptions } from '@/features/table/tableOptions'
import { usePageTitle } from '@/hooks/usePageTitle'
import { cn } from '@/lib/utils'
import type { Fetch } from '@/net/api'
import { loadReplay, loadReplayHead, ReplayError } from '@/net/replays'
import type { Replay, ReplayHead } from '@/protocol/generated'
import { ReplayTable } from './ReplayTable'
import { replayPath } from './place'
import type { ReplaySearch } from './place'

type Load =
  | { state: 'loading' }
  | { state: 'failed'; reason: ReplayError['reason'] }
  | { state: 'ready'; replay: Replay }

/** What a replay page is given; `fetch` and `options` stand in for the network and the window in tests. */
interface ReplayPageProps {
  game: string
  fetch?: Fetch
  options?: TableOptions
  /** The step the table opens at, clamped to the replay; the first by default. */
  start?: number
  /** The place the address asks for: the step and the seat, and what plays by itself. */
  place?: ReplaySearch
  /** Hears where the viewer stands, for the address. */
  onPlace?: (place: ReplaySearch) => void
}

const NO_PLACE: ReplaySearch = {}

/** `/replay/$gameId`: a finished game step by step, from any seat's side, with what the viewer may know. */
export function ReplayPage({ game, fetch, options, start = 0, place = NO_PLACE, onPlace }: ReplayPageProps) {
  usePageTitle('Replay')
  const [load, setLoad] = useState<Load>({ state: 'loading' })
  const [head, setHead] = useState<ReplayHead | null>()
  useEffect(() => {
    const abort = new AbortController()
    loadReplay(game, null, fetch, abort.signal).then(
      (replay) => setLoad({ state: 'ready', replay }),
      (error: unknown) => {
        if (abort.signal.aborted) return
        setLoad({ state: 'failed', reason: error instanceof ReplayError ? error.reason : 'failed' })
      },
    )
    loadReplayHead(game, fetch, abort.signal).then(
      (found) => {
        if (!abort.signal.aborted) setHead(found)
      },
      () => undefined,
    )
    return () => abort.abort()
  }, [game, fetch])

  if (load.state === 'loading') {
    return (
      <PageShell width="narrow" className="sm:pt-12">
        <Loading label="Loading the replay…">{null}</Loading>
      </PageShell>
    )
  }
  if (load.state === 'failed') {
    return (
      <PageShell width="narrow" className="sm:pt-12">
        <EmptyState
          as="h1"
          title={
            load.reason === 'not_found'
              ? 'No replay for this game'
              : load.reason === 'signed_out'
                ? 'Sign in to watch replays'
                : 'The replay could not be loaded'
          }
          action={
            load.reason === 'signed_out' ? (
              // The way back holds the whole address, so a shared link opens at its place after signing in.
              <Link
                to="/login"
                search={{ next: replayPath(game, place) }}
                className={cn(buttonVariants({ size: 'lg' }))}
              >
                Sign in
              </Link>
            ) : (
              <Link to="/games" className={cn(buttonVariants({ size: 'lg' }))}>
                My games
              </Link>
            )
          }
        >
          {load.reason === 'not_found'
            ? 'A game has a replay once it has ended.'
            : load.reason === 'signed_out'
              ? 'Replays are for signed-in players, like watching a running game.'
              : load.reason === 'network'
                ? 'Could not reach the server. Check your connection and try again.'
                : 'Something went wrong on the server. Try again later.'}
        </EmptyState>
      </PageShell>
    )
  }
  return (
    <ReplayTable
      game={game}
      first={load.replay}
      head={head}
      fetch={fetch}
      options={options}
      start={start}
      place={place}
      onPlace={onPlace}
    />
  )
}
