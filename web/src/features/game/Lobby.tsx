import { Link } from '@tanstack/react-router'
import { CircleAlertIcon } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { MouseEvent } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { anchor } from '@/features/learn/anchors'
import { GameOrigin } from '@/components/GameOrigin'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { useMediaQuery } from '@/hooks/useMediaQuery'
import { useAuth } from '@/features/auth/context'
import { cn } from '@/lib/utils'
import { useAfterDelay } from '@/hooks/useAfterDelay'
import { arrived, readiesOnArrival, startsOnArrival } from '@/lib/startOnArrival'
import { gameFormat } from '@/lib/houseRules'
import { MODE_WORDS, modeOf, teamChoices, teamOf } from '@/lib/teams'
import type { DecksApi } from '@/net/decks'
import { describeLobbyError, LobbyError } from '@/net/lobbyErrors'
import { preconsApi as sharedPrecons } from '@/net/precons'
import type { PreconsApi } from '@/net/precons'
import { LobbyChat } from '@/features/chat/LobbyChat'
import { DeckChooser, WIDE_QUERY } from './DeckChooser'
import { useGame, usePlay } from './gameContext'
import { Invites } from './Invites'
import { CopyInvite, JoinInvite } from './JoinInvite'
import { lobbyRows, lobbyStatus, mayReady, removable, summaryText } from './lobbyModel'
import type { LobbyRow, ReadyFacts } from './lobbyModel'
import { RANDOM_PRECON } from './randomDeck'
import { ReadyBar } from './ReadyBar'
import { LobbyQuestion } from './LobbyQuestion'
import { LobbyDeckLists, LobbyMulligans, LobbyRules } from './LobbyRules'
import { LobbySeatRow } from './LobbySeatRow'
import { LobbyVisibility } from './LobbyVisibility'
import { TeamColumns } from './TeamColumns'
import { seatListClasses } from './seatListShape'
import { useDeckChoice } from './useDeckChoice'
import { useHostInvites } from './useHostInvites'
import { useLobbyAnnouncement } from './useLobbyAnnouncement'
import { useLobbyControls } from './useLobbyControls'
import type { LobbyApi } from './useLobbyControls'
import { useSeatAccounts } from './useSeatAccounts'
import { useTeams } from './useTeams'
import { useVisibility } from './useVisibility'
import { ShowHandSwitch } from '@/features/table/watching/ShowHandSwitch'
import { VisibilityToggle } from './VisibilityToggle'

/** The seat that made the game: the only one that hands out the invite link and the code, lists the game, closes it and removes players. */
const FIRST_SEAT = 0

/** How long a game made to start at once may take before its lobby shows what it waits for. */
const START_OVERDUE_MS = 5000

/** The way into a game that starts by itself: an empty page, and a line once it takes longer than a blink. */
function GameStarting() {
  const slow = useAfterDelay(true)
  return (
    <PageShell>
      <p
        role="status"
        data-slot="game-starting"
        className={cn('text-center text-muted-foreground', !slow && 'sr-only')}
      >
        Shuffling the decks…
      </p>
    </PageShell>
  )
}

/** What `Lobby` takes. */
export interface LobbyProps {
  /** The calls of the controls: the shared client in the app. */
  api: LobbyApi
  /** The signed-in account's decks, for the deck chooser: the shared client in the app. */
  decks: DecksApi
  /** The precons for the deck chooser: the shared client in the app. */
  precons?: Pick<PreconsApi, 'list' | 'get'>
  /** This seat's token, or undefined when the page acts through the signed-in session. */
  token: string | undefined
}

/**
 * Who is at the table before the game starts: every seat with its name, its deck (name, format and how many cards
 * are played by hand), whether it is here and whether it is ready, a line that sums it up, who may find the game, this
 * seat's deck chooser until it is ready, and this seat's Ready, which needs a deck and can be taken back until the game
 * starts. The host also gets the invite link and the code, a toggle for who may find the game, a Remove button on
 * every player who joined, Add a bot on every open seat and Close game; everyone else gets Leave game. Each of those that cannot be undone asks
 * first. The server pushes the roster at every change; before the socket opens (and while it is down) the REST
 * lookup stands in.
 */
export function Lobby({ api, decks, token, precons = sharedPrecons }: LobbyProps) {
  const { game, session, lookup } = useGame()
  const { seat, seatCount, status, roster } = usePlay(
    useShallow((state) => ({
      seat: state.seat,
      seatCount: state.seatCount,
      status: state.status,
      roster: state.lobby,
    })),
  )
  const [refused, setRefused] = useState(false)
  const [previewing, setPreviewing] = useState<ReadyFacts['previewing']>(null)
  const open = status === 'open'
  // A tournament match has no player host: its organiser runs it, and seat 0 is a player like the others.
  const hosted = lookup.game?.tournament_match !== true
  const hostSeat = lookup.game?.host ?? FIRST_SEAT
  const host = hosted && seat === hostSeat
  const from = lookup.game?.from
  const known = lookup.game?.visibility
  const tableFormat = lookup.game?.format ?? 'normal'
  const format = gameFormat(tableFormat)
  const wide = useMediaQuery(WIDE_QUERY, true)
  const tableRules = lookup.game?.house_rules
  const controls = useLobbyControls({ api, game, token, started: lookup.game?.started === true })
  const visibility = useVisibility({
    api,
    game,
    credential: controls.credential,
    known,
    run: controls.run,
    stop: controls.stop,
  })
  // The roster is the server's latest word on the teams; before it the lookup's house rules stand in.
  const knownTeams = roster === null ? (tableRules?.teams ?? null) : (roster.teams ?? null)
  const teams = useTeams({
    api,
    game,
    credential: controls.credential,
    known: knownTeams,
    run: controls.run,
    stop: controls.stop,
  })
  const shownTeams = teams.shown
  const mode = modeOf(shownTeams)
  const invites = useHostInvites({ api, game, credential: controls.credential, host })
  // The seats with a link of their own came with the game; the server cannot give those back.
  const issued = useMemo(() => new Set(invites.seats.map((invite) => invite.seat)), [invites.seats])
  const seatsHeading = useRef<HTMLHeadingElement>(null)
  const note = useRef<HTMLDivElement>(null)
  const rows = useMemo(
    () => lobbyRows({ roster, info: lookup.game, open, seat, seatCount }),
    [roster, lookup.game, open, seat, seatCount],
  )
  const announced = useLobbyAnnouncement(rows, roster !== null || lookup.game !== null)
  const here = rows
    .filter((row) => row.connected)
    .map((row) => row.seat)
    .join(',')
  const accounts = useSeatAccounts(game, seat, `${status}|${here}`)
  const mine = rows.find((row) => row.you)
  const ready = mine?.ready ?? false
  // A seat the roster shows without a deck cannot press Ready: the server would refuse it, so the button says why.
  const needsDeck = !ready && mine !== undefined && !mayReady(mine)
  const editable = controls.stopped === null
  const [fillProblem, setFillProblem] = useState<string | null>(null)
  // A friend who stays away holds nobody up: a bot takes the open seat, and Remove opens it again.
  function fillSeat(open: number): void {
    setFillProblem(null)
    void controls
      .run(() => api.fillWithBot(game, open, RANDOM_PRECON, controls.credential))
      .then((outcome) => {
        // The button went with the press, so the list it stood in takes the focus; the row stays in sight.
        if (outcome.kind === 'done') seatsHeading.current?.focus({ preventScroll: true })
        if (outcome.kind !== 'failed') return
        const words = describeLobbyError(outcome.error, 'bot')
        if (outcome.error instanceof LobbyError && outcome.error.code === 'started') controls.stop(words)
        else setFillProblem(words)
      })
  }
  // The host puts any seat on a team, a player their own seat.
  const seatRow = (row: LobbyRow) => {
    const team = teamOf(shownTeams, row.seat)
    const changes = editable && from === undefined && (host || row.you)
    return (
      <LobbySeatRow
        key={row.seat}
        row={row}
        format={format}
        host={hosted && row.seat === hostSeat}
        account={accounts.bySeat.get(row.seat) ?? null}
        team={
          team === null || shownTeams === null
            ? undefined
            : {
                team,
                ...(changes
                  ? {
                      change: {
                        choices: teamChoices(shownTeams),
                        disabled: controls.busy,
                        onChange: (next: number) => teams.choose(row.seat, next, row.name),
                      },
                    }
                  : {}),
              }
        }
        remove={
          host && editable && removable(row, hostSeat, issued)
            ? {
                disabled: controls.busy,
                onPress: (opener) => controls.ask({ kind: 'remove', seat: row.seat, name: row.name }, opener),
              }
            : undefined
        }
        fill={
          host && editable && !row.named && lookup.game?.delve === undefined
            ? { disabled: controls.busy, onPress: () => fillSeat(row.seat) }
            : undefined
        }
      />
    )
  }
  const signedIn = useAuth((state) => state.status === 'signed-in')
  const deckChoice = useDeckChoice({
    api,
    game,
    seat: seat ?? 0,
    credential: controls.credential,
    current: mine?.deck,
    run: controls.run,
    stop: controls.stop,
  })

  // A request that found the game started has taken the buttons away: the words that say so take the focus.
  const { stoppedByRequest, asking } = controls
  useEffect(() => {
    if (stoppedByRequest && asking === null) note.current?.focus()
  }, [stoppedByRequest, asking])

  // A game made to start at once (a quick game against bots) and a table played again need no press here: the deck was
  // chosen on the way in.
  // It waits for the server's roster, the one place that says whether the seat holds its deck.
  const starting = open && mine?.deck != null && !ready && readiesOnArrival(game)
  useEffect(() => {
    if (!starting) return
    arrived(game)
    session.ready()
  }, [starting, game, session])

  // Such a game shows no lobby on its way: the player chose everything before. The lobby is there once something holds
  // the start up, a seat without its deck or a server that does not begin.
  const [quick] = useState(() => startsOnArrival(game))
  const overdue = useAfterDelay(quick, START_OVERDUE_MS)
  const passing = quick && !overdue && controls.stopped === null && (mine === undefined || mine.deck != null)

  function toggleReady(event: MouseEvent<HTMLButtonElement>): void {
    // The second click of a double click is not a second decision: on a fast connection the label has flipped by then.
    if (event.detail > 1) return
    setRefused(!(ready ? session.notReady() : session.ready()))
  }

  const summary = lobbyStatus(rows)

  if (passing) return <GameStarting />

  // `grid-cols-1` is `minmax(0, 1fr)`: a long unbroken name or username may not stretch the column past the screen.
  return (
    <PageShell
      width="wide"
      className="grid grid-cols-1 gap-6 min-[1000px]:grid-cols-[minmax(0,22rem)_minmax(0,1fr)] min-[1280px]:grid-cols-[minmax(0,26rem)_minmax(0,1fr)] min-[1000px]:grid-rows-[auto_1fr] min-[1000px]:items-start"
    >
      <div
        data-slot="lobby-game"
        {...anchor('lobby.game')}
        className="grid min-w-0 grid-cols-1 gap-4 min-[1000px]:col-start-1 min-[1000px]:row-start-1"
      >
        <div>
          <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
            <h1 className="text-2xl font-semibold tracking-tight">Waiting for players</h1>
            {host ? <CopyInvite invites={invites} /> : null}
          </div>
          <p data-slot="lobby-format" className="mt-1 text-base">
            <span className="font-medium">{format === 'commander' ? 'Commander' : 'Normal'} game</span>
            <span className="text-muted-foreground"> · {rows.length || seatCount || '?'} seats</span>
            {mode === 'free_for_all' ? null : (
              <span data-slot="lobby-mode" className="text-muted-foreground">
                {' · '}
                {MODE_WORDS[mode].name}
              </span>
            )}
            <LobbyMulligans rules={tableRules} format={tableFormat} seats={rows.length || seatCount} />
          </p>
          {from === undefined ? null : <GameOrigin from={from} className="mt-2" />}
          <LobbyRules rules={tableRules} format={tableFormat} seats={rows.length || seatCount || 2} />
          {lookup.game === undefined || lookup.game === null ? null : <LobbyDeckLists rules={tableRules} />}
          {host && editable && visibility.shown !== undefined ? (
            <VisibilityToggle shown={visibility.shown} control={visibility} busy={controls.busy} />
          ) : (
            <LobbyVisibility visibility={known} />
          )}
        </div>

        <section
          aria-labelledby="seats-title"
          data-slot="lobby-status"
          data-done={summary.done || undefined}
          className="surface grid gap-3 p-4"
        >
          <h2
            id="seats-title"
            ref={seatsHeading}
            tabIndex={-1}
            className="text-lg font-semibold outline-none"
          >
            Seats
          </h2>
          <div
            aria-hidden="true"
            className="h-1.5 overflow-hidden rounded-full bg-muted"
            data-slot="lobby-progress-bar"
          >
            <span
              className="block h-full rounded-full bg-support-verified transition-[width] duration-base ease-out"
              style={{ width: `${summary.seats === 0 ? 0 : (summary.ready / summary.seats) * 100}%` }}
            />
          </div>
          {/* Two lines are kept, so the seats stand still as the names in it come and go. */}
          <p data-slot="lobby-summary" className="min-h-[2lh] text-base font-medium [overflow-wrap:anywhere]">
            {summaryText(rows)}
          </p>
          {shownTeams === null ? (
            <ul aria-label="Seats" className={cn('divide-y rounded-lg border', seatListClasses(rows.length))}>
              {rows.map((row) => seatRow(row))}
            </ul>
          ) : (
            <TeamColumns teams={shownTeams} rows={rows} renderRow={seatRow} />
          )}
          {shownTeams === null ? null : (
            <>
              <p data-slot="teams-note" aria-live="polite" className="text-sm empty:hidden">
                {teams.note}
              </p>
              {teams.problem === null ? null : (
                <p data-slot="teams-problem" role="alert" className="text-sm text-destructive">
                  {teams.problem}
                </p>
              )}
              {teams.unready === null ? null : (
                <p data-slot="teams-unready" className="text-sm text-muted-foreground">
                  Before the game can start: {teams.unready}
                </p>
              )}
            </>
          )}
          {fillProblem === null ? null : (
            <p data-slot="lobby-fill-problem" role="alert" className="text-sm text-destructive">
              {fillProblem}
            </p>
          )}
          <p
            data-slot="lobby-removed"
            aria-live="polite"
            aria-atomic="true"
            className="text-sm [overflow-wrap:anywhere] empty:hidden"
          >
            {controls.removed}
          </p>
          {roster === null && lookup.game === null && lookup.failed ? (
            <p className="text-xs text-muted-foreground">
              Could not load the names and who is here. This page keeps trying.
            </p>
          ) : null}
          {accounts.saved ? (
            <p data-slot="seat-saved" className="text-xs break-words text-muted-foreground">
              You are signed in as {accounts.me}. This seat is saved to your account, so you can rejoin it
              from{' '}
              <Link to="/games" className="font-medium text-foreground underline underline-offset-3">
                My games
              </Link>{' '}
              without the link.
            </p>
          ) : null}
          {/* No role: the connection banner is the page's status, and a second one would make both ambiguous. */}
          <p aria-live="polite" aria-atomic="true" className="sr-only" data-slot="lobby-announcement">
            {announced}
          </p>
        </section>

        {/* Under the seats, which stand on the first screen beside the deck chooser; the host scrolls a little for the link. */}
        {host ? <JoinInvite invites={invites} /> : null}

        <Invites game={game} invites={invites} mine={seat} />

        {/* Set once, so it stands here and not in the bar, which takes its room from the decks. */}
        {seat === null || !wide ? null : <ShowHandSwitch />}
      </div>

      {/* On a phone this wrapper takes no box of its own, so the Ready bar can stick to the bottom of the page. */}
      <div
        data-slot="lobby-deck"
        {...anchor('lobby.deck')}
        className="contents min-[1000px]:col-start-2 min-[1000px]:row-span-2 min-[1000px]:row-start-1 min-[1000px]:sticky min-[1000px]:top-6 min-[1000px]:flex min-[1000px]:h-[calc(100dvh-7.5rem)] min-[1000px]:min-h-136 min-[1000px]:flex-col min-[1000px]:gap-3"
      >
        {seat === null || !editable ? null : from !== undefined ? (
          <section data-slot="lobby-plays-on" className="surface grid gap-1 p-4">
            <h2 className="text-lg font-semibold">The game goes on where it was</h2>
            <p className="text-muted-foreground">
              Everybody has the cards, the lives and the board of that moment. Only the libraries are shuffled
              again.
            </p>
          </section>
        ) : (
          <DeckChooser
            api={api}
            decks={decks}
            precons={precons}
            game={game}
            format={format}
            signedIn={signedIn}
            current={mine?.deck}
            ready={ready}
            busy={controls.busy}
            choice={deckChoice}
            onPreview={setPreviewing}
          />
        )}
        <ReadyBar
          open={open}
          busy={controls.busy}
          ready={ready}
          needsDeck={needsDeck}
          previewing={previewing}
          onToggle={toggleReady}
          above={seat === null ? null : <LobbyChat />}
        >
          {refused ? (
            <Alert variant="destructive">
              <CircleAlertIcon aria-hidden="true" />
              <AlertDescription className="text-foreground">
                That did not go through because the connection is not open. Try again in a moment.
              </AlertDescription>
            </Alert>
          ) : null}
          {controls.stopped === null ? null : (
            <Alert ref={note} tabIndex={-1} data-slot="lobby-stopped" className="outline-none">
              <CircleAlertIcon aria-hidden="true" />
              <AlertDescription className="text-foreground">{controls.stopped}</AlertDescription>
            </Alert>
          )}
        </ReadyBar>
      </div>

      {/* On a phone the bar holds what is pressed now; this switch is set once, below the deck. */}
      {seat === null || wide ? null : <ShowHandSwitch />}

      {/* After Ready in the reading order, so the one control that ends something is the last. */}
      {!editable ? null : (
        <div
          data-slot="lobby-leave"
          className="flex flex-wrap items-center gap-3 border-t pt-4 min-[1000px]:col-start-1 min-[1000px]:row-start-2"
        >
          {host ? (
            <Button
              type="button"
              variant="destructive"
              data-slot="close-game"
              disabled={controls.busy}
              onClick={(event) => controls.ask({ kind: 'close' }, event.currentTarget)}
            >
              Close game
            </Button>
          ) : (
            <Button
              type="button"
              variant="outline"
              data-slot="leave-game"
              disabled={controls.busy}
              onClick={(event) => controls.ask({ kind: 'leave' }, event.currentTarget)}
            >
              Leave game
            </Button>
          )}
          <span className="text-sm text-muted-foreground">
            {host ? 'Ends the game for everyone.' : 'Gives your seat back.'}
          </span>
        </div>
      )}

      {controls.asking === null ? null : (
        <LobbyQuestion
          asking={controls.asking}
          busy={controls.busy}
          seats={() => seatsHeading.current}
          note={() => note.current}
          onConfirm={controls.confirm}
          onCancel={controls.cancel}
          onClosed={controls.closed}
        />
      )}
    </PageShell>
  )
}
