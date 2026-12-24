import { Link } from '@tanstack/react-router'
import { ChevronFirst, ChevronLast, ChevronLeft, ChevronRight, Pause, Play } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { Button, buttonVariants } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { GameContext } from '@/features/game/gameContext'
import type { GameContextValue } from '@/features/game/gameContext'
import { GameTable } from '@/features/table/GameTable'
import { SpectatorControlsContext, TableOptionsContext } from '@/features/table/tableOptions'
import type { TableOptions } from '@/features/table/tableOptions'
import { usePageTitle } from '@/hooks/usePageTitle'
import { cn } from '@/lib/utils'
import type { Fetch } from '@/net/api'
import { loadReplay, ReplayError } from '@/net/replays'
import { createPlayStore, initialPlayState } from '@/play/store'
import { indexById } from '@/play/view'
import type { PlayerId, Replay } from '@/protocol/generated'
import { createCursor, startSeat, withPerspective } from './replayModel'
import { createReplayPages } from './replayPages'
import { replaySession } from './replaySession'

/** How long each step shows while the replay plays. */
export const PLAY_STEP_MS = 900

/**
 * The table options of a replay: no sound cues and no tour, the strip says whose turn it is; the animations of each step
 * play as at the table.
 */
const OPTIONS: TableOptions = { sounds: false, tour: false, replay: true }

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
}

/** `/replay/$gameId`: a finished game step by step, from any seat's side, with what the viewer may know. */
export function ReplayPage({ game, fetch, options, start = 0 }: ReplayPageProps) {
  usePageTitle('Replay')
  const [load, setLoad] = useState<Load>({ state: 'loading' })
  useEffect(() => {
    const abort = new AbortController()
    loadReplay(game, null, fetch, abort.signal).then(
      (replay) => setLoad({ state: 'ready', replay }),
      (error: unknown) => {
        if (abort.signal.aborted) return
        setLoad({ state: 'failed', reason: error instanceof ReplayError ? error.reason : 'failed' })
      },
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
            <Link to="/games" className={cn(buttonVariants({ size: 'lg' }))}>
              My games
            </Link>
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
  return <ReplayTable game={game} first={load.replay} fetch={fetch} options={options} start={start} />
}

/** A seat's view being loaded after it was chosen, or one that did not load. */
type Switch = { seat: PlayerId; state: 'loading' | 'failed' } | null

/** The table of a loaded replay with its controls. */
function ReplayTable({
  game,
  first,
  fetch,
  options,
  start,
}: {
  game: string
  first: Replay
  fetch?: Fetch
  options?: TableOptions
  start: number
}) {
  const tableOptions = useMemo(() => ({ ...OPTIONS, ...options }), [options])
  // Each seat's view loads once, page by page, when first chosen; every seat's replay has the same steps.
  const [, setLoaded] = useState(0)
  const [pages] = useState(() => {
    const made = createReplayPages(game, fetch, () => setLoaded((count) => count + 1))
    made.start(first)
    return made
  })
  useEffect(() => {
    pages.resume()
    return () => pages.stop()
  }, [pages])
  const [seat, setSeat] = useState<PlayerId>(() => startSeat(first))
  const [switching, setSwitching] = useState<Switch>(null)
  const shown = pages.get(seat)
  const steps = shown?.steps ?? first.steps
  const cursor = useMemo(() => createCursor(steps), [steps])
  const last = first.total - 1
  // Steps grow in place as pages arrive; the table shows the wanted step once it has loaded, the last loaded till then.
  const loaded = steps.length
  const [index, setIndex] = useState(() => Math.max(0, Math.min(last, Math.trunc(start))))
  const at = Math.min(index, loaded - 1)
  const [playing, setPlaying] = useState(false)
  const [store] = useState(createPlayStore)
  const open = (to: PlayerId) => {
    pages.choose(to)
    setSwitching({ seat: to, state: 'loading' })
    pages.open(to).then(
      () => {
        if (pages.chosen() !== to) return
        setSeat(to)
        setSwitching(null)
      },
      () => {
        if (pages.chosen() === to) setSwitching({ seat: to, state: 'failed' })
      },
    )
  }
  const choose = (to: PlayerId) => {
    if (pages.get(to) === undefined) return open(to)
    pages.choose(to)
    setSeat(to)
    setSwitching(null)
  }
  const context = useMemo<GameContextValue>(() => {
    const seats = first.names.map((name, at) => ({ seat: at, name }))
    return {
      game,
      session: replaySession(store),
      lookup: {
        game: { started: true, seats, connected: [], ready: [], result: first.result ?? null },
        missing: false,
        failed: false,
      },
    }
  }, [game, first, store])

  useEffect(() => {
    if (cursor === null) return
    const frame = cursor(at)
    store.setState({
      ...initialPlayState(),
      status: 'open',
      seat,
      seatCount: first.names.length,
      view: withPerspective(frame.view, seat),
      objectsById: indexById(frame.view.objects),
      seq: frame.seq,
      log: frame.log,
      phase: 'playing',
    })
  }, [cursor, at, seat, first, store])

  // Playing stops by itself at the last step and waits at a step that has not loaded yet.
  const running = playing && index < last
  const waiting = running && index + 1 >= loaded
  useEffect(() => {
    if (!running || waiting) return undefined
    const timer = window.setTimeout(() => setIndex((at) => Math.min(last, at + 1)), PLAY_STEP_MS)
    return () => window.clearTimeout(timer)
  }, [running, waiting, index, last])

  if (cursor === null) {
    return (
      <PageShell width="narrow" className="sm:pt-12">
        <EmptyState as="h1" title="The replay could not be loaded">
          The server sent a replay this page cannot read.
        </EmptyState>
      </PageShell>
    )
  }
  const go = (to: number) => {
    setPlaying(false)
    setIndex(Math.max(0, Math.min(last, to)))
  }
  const name = (of: PlayerId) => first.names[of] ?? ''
  const status =
    switching?.state === 'loading'
      ? { text: `Loading ${name(switching.seat)}’s view…`, failed: false, retry: null }
      : switching?.state === 'failed'
        ? {
            text: `${name(switching.seat)}’s view did not load.`,
            failed: true,
            retry: () => open(switching.seat),
          }
        : shown?.failed === true
          ? { text: 'Some steps did not load.', failed: true, retry: () => pages.retry(seat) }
          : index >= loaded
            ? { text: 'Loading steps…', failed: false, retry: null }
            : null
  // In the pass controls' place, which a replay has no use for: it covers no card, log line or board.
  const controls = (
    <div
      role="toolbar"
      aria-label="Replay"
      data-slot="replay-controls"
      className="flex h-full flex-wrap content-center items-center justify-center gap-x-1 gap-y-1.5 overflow-y-auto p-2"
    >
      <div className="flex items-center">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="First step"
          disabled={index === 0}
          onClick={() => go(0)}
        >
          <ChevronFirst aria-hidden="true" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Step back"
          disabled={index === 0}
          onClick={() => go(index - 1)}
        >
          <ChevronLeft aria-hidden="true" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={running ? 'Pause' : 'Play'}
          data-slot="replay-play"
          disabled={index === last}
          onClick={() => setPlaying(!running)}
        >
          {running ? <Pause aria-hidden="true" /> : <Play aria-hidden="true" />}
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Step forward"
          disabled={index === last}
          onClick={() => go(index + 1)}
        >
          <ChevronRight aria-hidden="true" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Last step"
          disabled={index === last}
          onClick={() => go(last)}
        >
          <ChevronLast aria-hidden="true" />
        </Button>
      </div>
      <div className="flex min-w-0 grow basis-40 items-center gap-1">
        <input
          type="range"
          aria-label="Step"
          className="min-w-0 flex-1 pointer-coarse:h-11"
          min={0}
          max={last}
          value={index}
          onChange={(event) => go(Number(event.target.value))}
        />
        <span data-slot="replay-step" className="shrink-0 px-1 text-xs tabular-nums text-muted-foreground">
          {index + 1} / {last + 1}
        </span>
      </div>
      <NativeSelect
        size="sm"
        className="max-w-full"
        aria-label="Seen from"
        data-slot="replay-seat"
        value={String(switching?.seat ?? seat)}
        aria-describedby="replay-status"
        onChange={(event) => choose(Number(event.target.value))}
      >
        {first.names.map((name, at) => (
          <NativeSelectOption key={at} value={String(at)}>
            {`Seen from ${name}${first.seat === at ? ' (you)' : ''}`}
          </NativeSelectOption>
        ))}
      </NativeSelect>
      <span
        id="replay-status"
        role="status"
        data-slot="replay-status"
        className={cn('flex shrink-0 items-center gap-1 text-xs', status === null && 'sr-only')}
      >
        {status === null ? null : (
          <>
            <span className={status.failed ? 'text-destructive' : 'text-muted-foreground'}>
              {status.text}
            </span>
            {status.retry === null ? null : (
              <Button size="sm" variant="ghost" onClick={status.retry}>
                Try again
              </Button>
            )}
          </>
        )}
      </span>
    </div>
  )
  return (
    <GameContext value={context}>
      <TableOptionsContext value={tableOptions}>
        <SpectatorControlsContext value={controls}>
          <GameTable />
        </SpectatorControlsContext>
      </TableOptionsContext>
    </GameContext>
  )
}
