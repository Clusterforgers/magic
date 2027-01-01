/** The table of a loaded replay with its time line, its moments and its controls. */
import { KeyboardIcon } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { PageShell } from '@/components/PageShell'
import { Button } from '@/components/ui/button'
import { DropdownMenuItem } from '@/components/ui/dropdown-menu'
import { GameContext } from '@/features/game/gameContext'
import type { GameContextValue } from '@/features/game/gameContext'
import { GameTable } from '@/features/table/GameTable'
import { LANDSCAPE_MAX_HEIGHT, breakpointOf } from '@/features/table/layout'
import { SpectatorControlsContext, TableOptionsContext } from '@/features/table/tableOptions'
import type { TableOptions } from '@/features/table/tableOptions'
import { useViewport } from '@/features/table/useViewport'
import { cn } from '@/lib/utils'
import type { Fetch } from '@/net/api'
import { AgainLink, useAgainOffer } from '@/features/again/AgainLink'
import { api } from '@/net/api'
import { createPlayStore, initialPlayState } from '@/play/store'
import { indexById } from '@/play/view'
import type { ObjectId, PlayerId, Replay, ReplayHead, ReplayMoment } from '@/protocol/generated'
import { NextAction } from './NextAction'
import { HighlightsButton, SeatSelect, SpeedSelect, Transport } from './ReplayControls'
import { Line, MomentRow } from './ReplayFoot'
import type { FootProps } from './ReplayFoot'
import { PlayOnButton, PlayOnDialog, usePlayOnOffer } from './PlayOn'
import { ReplayKeysDialog } from './ReplayKeysDialog'
import { momentAt, momentBeside } from './highlights'
import { useReplayKeys } from './keys'
import type { ReplayKey } from './keys'
import { momentText, winnerText } from './momentWords'
import { nextAction } from './nextAction'
import { outlineOf, turnAt, turnStep } from './outline'
import { askedMoment, momentSearch, replayPath } from './place'
import type { ReplaySearch } from './place'
import { ReplayWalkContext } from './replayContext'
import type { ReplayWalk } from './replayContext'
import { reactionsBetween } from './reactions'
import { createCursor, startSeat, withPerspective } from './replayModel'
import { createReplayPages } from './replayPages'
import { replaySession } from './replaySession'
import { SPEEDS, usePlayback } from './usePlayback'

/**
 * The table options of a replay: no sound cues and no tour, the strip says whose turn it is; the animations of each step
 * play as at the table.
 */
const OPTIONS: TableOptions = { sounds: false, tour: false, replay: true, CardAction: NextAction }

/** The px under the table: the time line and the row of moments, or the time line alone. */
export const FOOT_PX = 92
export const FOOT_LINE_PX = 52

/** How long a place stands before the address takes it, so a drag along the line writes it once. */
const PLACE_MS = 300

/** A seat's view being loaded after it was chosen, or one that did not load. */
type Switch = { seat: PlayerId; state: 'loading' | 'failed' } | null

interface ReplayTableProps {
  game: string
  first: Replay
  /** What the replay holds; null where the server sends none, undefined until it has answered. */
  head: ReplayHead | null | undefined
  fetch?: Fetch
  options?: TableOptions
  start: number
  /** The place the address asks for. */
  place: ReplaySearch
  onPlace?: (place: ReplaySearch) => void
}

export function ReplayTable({ game, first, head, fetch, options, start, place, onPlace }: ReplayTableProps) {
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
  // The number after the last seat stands for the table itself, as on the wire.
  const table = first.names.length
  const shown = pages.get(seat)
  const steps = shown?.steps ?? first.steps
  const offer = useAgainOffer(api, game)
  const cursor = useMemo(() => createCursor(steps), [steps])
  const last = first.total - 1
  // Steps grow in place as pages arrive; the table shows the wanted step once it has loaded, the last loaded till then.
  const loaded = steps.length
  const outline = useMemo(
    () =>
      outlineOf(
        head ?? null,
        first.total === loaded || head == null ? steps.slice(0, loaded) : [],
        first.total,
      ),
    [head, steps, loaded, first.total],
  )
  const playback = usePlayback({
    last,
    loaded,
    moments: outline.moments,
    start: place.step === undefined ? start : place.step - 1,
  })
  const { index, show, go, playMoment, toggleHighlights } = playback
  const at = Math.min(index, loaded - 1)
  const [store] = useState(createPlayStore)
  const [session] = useState(() => replaySession(store))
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

  // The address is read once: its seat at the start, what it plays once the moments are known.
  const asked = useRef<ReplaySearch | null>(place)
  useEffect(() => {
    if (head === undefined || asked.current === null) return
    const { play, step } = asked.current
    const wanted = askedMoment(outline.moments, first.names, asked.current)
    asked.current = null
    if (wanted !== undefined) playMoment(wanted)
    else if (play === 'highlights' && outline.moments.length > 0) toggleHighlights()
    else if (play === 'moment' && step !== undefined) {
      const there = outline.moments.find((one) => one.to === step - 1)
      if (there !== undefined) playMoment(there)
    }
  }, [head, outline, first.names, playMoment, toggleHighlights])
  const openSeat = useRef(place.seat)
  useEffect(() => {
    const to = openSeat.current === 'table' ? table : openSeat.current
    openSeat.current = undefined
    if (to !== undefined && to !== startSeat(first) && to <= table) choose(to)
    // Runs once: later seats are the viewer's own choice.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  const wantedSeat = switching?.seat ?? seat
  const spot = useMemo<ReplaySearch | null>(() => {
    const from =
      wantedSeat === startSeat(first) ? undefined : wantedSeat === table ? ('table' as const) : wantedSeat
    if (show === 'highlights') return { seat: from, play: 'highlights' }
    return show === 'off' ? { step: index === 0 ? undefined : index + 1, seat: from } : null
  }, [show, index, wantedSeat, first, table])
  useEffect(() => {
    if (spot === null || onPlace === undefined || asked.current !== null) return undefined
    const timer = window.setTimeout(() => onPlace(spot), PLACE_MS)
    return () => window.clearTimeout(timer)
  }, [spot, onPlace, head])

  const context = useMemo<GameContextValue>(() => {
    const seats = first.names.map((name, at) => ({ seat: at, name }))
    return {
      game,
      session,
      lookup: {
        game: { started: true, seats, connected: [], ready: [], result: first.result ?? null },
        missing: false,
        failed: false,
      },
    }
  }, [game, first, session])

  // One step forward plays what happened; anything further is another place in the film, whose way there does not play.
  const drawn = useRef({ at, seat, jumps: 0 })
  useEffect(() => {
    if (cursor === null) return
    const before = drawn.current
    const jumps = before.seat === seat && at === before.at + 1 ? before.jumps : before.jumps + 1
    drawn.current = { at, seat, jumps }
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
      snapshots: jumps,
      phase: 'playing',
    })
  }, [cursor, at, seat, first, store])

  // What people showed the table comes again as the replay walks past it; a jump shows that of the step it lands on.
  const reached = useRef(at)
  useEffect(() => {
    const from = reached.current
    reached.current = at
    for (const reaction of reactionsBetween(head?.reactions ?? [], from, at)) session.react(reaction)
  }, [at, head, session])

  const looked = useRef<ObjectId | null>(null)
  const walk = useMemo<ReplayWalk>(
    () => ({
      nextOf: (card) =>
        nextAction(steps.slice(0, loaded), card, at) ?? (loaded < first.total ? 'loading' : null),
      go,
      look: (card) => {
        looked.current = card
      },
    }),
    [steps, loaded, at, go, first.total],
  )

  const [keysOpen, setKeysOpen] = useState(false)
  // The check behind the offer takes a while for a long game, so it runs while the replay is watched.
  const [playingOn, setPlayingOn] = useState(false)
  const played = first.seat !== null
  const canPlayOn = usePlayOnOffer(game, played && head !== undefined, fetch)
  const room = useViewport(options?.viewport)
  const phone = breakpointOf(room.width) === 'xs'
  // A phone on its side has room for two rows; the others scroll.
  const flat = !phone && room.height < LANDSCAPE_MAX_HEIGHT && room.width > room.height
  const small = phone || flat
  const rows =
    offer !== null ||
    played ||
    head === undefined ||
    outline.moments.length > 0 ||
    outline.rebuilt ||
    outline.cutShort !== null
  const foot = small ? 0 : rows ? FOOT_PX : FOOT_LINE_PX
  const help = useMemo(
    () => (
      <DropdownMenuItem onClick={() => setKeysOpen(true)}>
        <KeyboardIcon aria-hidden="true" />
        Keys of the replay
      </DropdownMenuItem>
    ),
    [],
  )
  const tableOptions = useMemo(() => ({ ...OPTIONS, help, foot, ...options }), [options, help, foot])

  const beside = (by: 1 | -1): void => {
    const moment = momentBeside(outline.moments, index, by, last)
    if (moment !== undefined) playMoment(moment)
  }
  const faster = (by: 1 | -1): void => {
    const next = SPEEDS[SPEEDS.indexOf(playback.speed) + by]
    if (next !== undefined) playback.setSpeed(next)
  }
  const acts: Record<ReplayKey, () => void> = {
    play: () => (index < last || show !== 'off' ? playback.toggle() : undefined),
    forward: () => go(index + 1),
    back: () => go(index - 1),
    nextTurn: () => go(turnStep(outline.turns, index, 1, last)),
    lastTurn: () => go(turnStep(outline.turns, index, -1, last)),
    first: () => go(0),
    last: () => go(last),
    highlights: () => (outline.moments.length > 0 ? toggleHighlights() : undefined),
    nextMoment: () => beside(1),
    lastMoment: () => beside(-1),
    faster: () => faster(1),
    slower: () => faster(-1),
    card: () => {
      const next = looked.current === null ? null : walk.nextOf(looked.current)
      if (typeof next === 'number') go(next)
    },
  }
  useReplayKeys((key) => acts[key]())

  const teams = steps[0]?.table.house_rules?.teams
  const name = useCallback((of: PlayerId) => first.names[of] ?? `Seat ${of + 1}`, [first])
  const textOf = useCallback(
    (moment: ReplayMoment) =>
      momentText(moment, {
        seat: name,
        winner: winnerText(first.result, teams, name),
        result: first.result,
      }),
    [name, first, teams],
  )

  if (cursor === null) {
    return (
      <PageShell width="narrow" className="sm:pt-12">
        <EmptyState as="h1" title="The replay could not be loaded">
          The server sent a replay this page cannot read.
        </EmptyState>
      </PageShell>
    )
  }
  const viewOf = (of: PlayerId, first = false) =>
    of === table ? `${first ? 'The' : 'the'} view from the table` : `${name(of)}’s view`
  const status =
    switching?.state === 'loading'
      ? { text: `Loading ${viewOf(switching.seat)}…`, failed: false, retry: null }
      : switching?.state === 'failed'
        ? {
            text: `${viewOf(switching.seat, true)} did not load.`,
            failed: true,
            retry: () => open(switching.seat),
          }
        : shown?.failed === true
          ? { text: 'Some steps did not load.', failed: true, retry: () => pages.retry(seat) }
          : index >= loaded
            ? { text: 'Loading steps…', failed: false, retry: null }
            : null
  const statusLine: ReactNode = (
    <span
      id="replay-status"
      role="status"
      data-slot="replay-status"
      className={cn(
        'absolute inset-0 z-10 m-auto flex h-fit w-fit items-center gap-1 rounded-full border bg-popover px-3 py-0.5 text-xs shadow-e2',
        status === null && 'sr-only',
      )}
    >
      {status === null ? null : (
        <>
          <span className={status.failed ? 'text-destructive' : 'text-muted-foreground'}>{status.text}</span>
          {status.retry === null ? null : (
            <Button size="xs" variant="ghost" className="hit-area" onClick={status.retry}>
              Try again
            </Button>
          )}
        </>
      )}
    </span>
  )
  const parts: FootProps = {
    outline,
    index,
    narrow: small,
    now: playback.one ?? momentAt(outline.moments, index, last),
    nameOf: name,
    textOf,
    linkOf: (moment) =>
      `${globalThis.location.origin}${replayPath(game, momentSearch(moment, wantedSeat === table ? 'table' : wantedSeat))}`,
    onStep: go,
    onMoment: playMoment,
    // Beside Play on a phone has no room for its word and a whole moment.
    highlights: flat ? null : <HighlightsButton playback={playback} short={small && played} />,
    playOn: played ? (
      <PlayOnButton
        short={small}
        // The moments between the two buttons keep the width of one.
        sign={small && offer !== null}
        onOpen={() => {
          // It stands still at the step the window speaks of.
          go(index)
          setPlayingOn(true)
        }}
      />
    ) : null,
    again:
      offer === null ? null : <AgainLink offer={offer} short={flat ? 'sign' : phone ? 'words' : undefined} />,
    status: statusLine,
  }
  const seatSelect = (
    <SeatSelect
      names={first.names}
      own={first.seat}
      value={wantedSeat}
      onSeat={choose}
      short={small}
      className={flat ? 'min-w-24 flex-1' : small ? 'flex-1' : 'max-w-52'}
    />
  )
  const count = (
    <span data-slot="replay-step" className="shrink-0 px-1 text-xs tabular-nums text-muted-foreground">
      {index + 1} / {last + 1}
    </span>
  )
  // In the pass controls' place, which a replay has no use for: it covers no card, log line or board.
  const controls = (
    <div
      role="toolbar"
      aria-label="Replay"
      data-slot="replay-controls"
      data-replay-part=""
      className={cn(
        'flex h-full flex-col justify-center-safe gap-1.5 overflow-y-auto',
        small ? 'py-1' : 'items-center p-2',
      )}
    >
      {small ? <Line {...parts} /> : null}
      {small ? (
        <div className="flex min-w-0 flex-wrap items-center justify-between gap-x-1 gap-y-1.5 px-1.5">
          <Transport playback={playback} turns={outline.turns} last={last} short />
          {flat && outline.moments.length > 0 ? <HighlightsButton playback={playback} short /> : null}
          <SpeedSelect playback={playback} />
          {seatSelect}
          <span className="sr-only">{count}</span>
        </div>
      ) : (
        <>
          <Transport playback={playback} turns={outline.turns} last={last} />
          <div className="flex items-center gap-1.5">
            <SpeedSelect playback={playback} />
            {seatSelect}
          </div>
          {count}
        </>
      )}
      {small ? <MomentRow {...parts} /> : null}
    </div>
  )
  return (
    <GameContext value={context}>
      <ReplayWalkContext value={walk}>
        <TableOptionsContext value={tableOptions}>
          <SpectatorControlsContext value={controls}>
            <GameTable />
          </SpectatorControlsContext>
        </TableOptionsContext>
        {small ? null : (
          <section
            aria-label="Time line"
            data-slot="replay-foot"
            data-replay-part=""
            style={{ height: foot }}
            className="relative z-10 flex flex-col justify-center gap-1 border-t bg-surface"
          >
            <Line {...parts} />
            <MomentRow {...parts} />
          </section>
        )}
        {played ? (
          <PlayOnDialog
            game={game}
            step={index}
            turn={turnAt(outline.turns, index)?.turn ?? 0}
            open={playingOn}
            onOpenChange={setPlayingOn}
            load={canPlayOn.load}
            again={canPlayOn.again}
            onStep={go}
            fetch={fetch}
          />
        ) : null}
        <ReplayKeysDialog open={keysOpen} onOpenChange={setKeysOpen} />
      </ReplayWalkContext>
    </GameContext>
  )
}
