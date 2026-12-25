import { Link } from '@tanstack/react-router'
import { BotIcon, EyeIcon, FlagIcon, HandshakeIcon, PlusIcon, SwordsIcon, TrophyIcon } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { useFitWindow } from '@/components/appChrome'
import { PageShell } from '@/components/PageShell'
import { Pill } from '@/components/Pill'
import { TeamBadge } from '@/components/TeamBadge'
import { Button, buttonVariants } from '@/components/ui/button'
import { useAuth } from '@/features/auth/context'
import { PlayAgain } from '@/features/quickplay/PlayAgain'
import { loadSetup } from '@/features/quickplay/quickPlay'
import { useQuickPlay } from '@/features/quickplay/useQuickPlay'
import { formatTurnTime, turnTimeText } from '@/lib/turnTime'
import { teamName, winningSeats } from '@/lib/teams'
import { cn } from '@/lib/utils'
import { useGame, usePlay } from './gameContext'
import { describeResult, endKind, seatOutcomes } from './outcome'
import type { EndKind } from './outcome'
import { SeatFace } from './SeatFace'
import { seatName } from './useGameInfo'
import { WinBurst, WinnerBanner } from './WinBurst'

// The awards load after the result is drawn, so the game's own code does not carry them.
const EndAwards = lazy(() =>
  import('@/features/stats/EndAwards').then((module) => ({ default: module.EndAwards })),
)

const EndMoments = lazy(() =>
  import('@/features/replay/EndMoments').then((module) => ({ default: module.EndMoments })),
)

/** The picture of each ending: a trophy for a win, crossed swords for a loss, a handshake, a flag for a concession. */
const ICON: Record<EndKind, LucideIcon> = {
  won: TrophyIcon,
  lost: SwordsIcon,
  drawn: HandshakeIcon,
  conceded: FlagIcon,
}

/** The small line above the headline; a concession and a seat that left say so here as well as in the sentence. */
const EYEBROW: Record<EndKind, string> = {
  won: 'Game over',
  lost: 'Game over',
  drawn: 'Game over',
  conceded: 'Game over · Conceded',
}

/**
 * The end of the game: who won and how, how each seat finished, the awards of the game for an account that
 * played it, its best moments in the replay, and the ways on (the same quick game again, another one, a new game, the Play page and, for an account, My
 * games and Stats). `onReview` adds a button that closes the result for a look at the final table and log (see
 * `ReviewBar`). The page fits the window under the header; only the list of seats scrolls, so the headline and the
 * buttons stay in view at any size.
 */
export function GameOver({ onReview }: { onReview?: () => void }) {
  useFitWindow()
  const { game, lookup } = useGame()
  const { result, seat, view } = usePlay(
    useShallow((state) => ({ result: state.result, seat: state.seat, view: state.view })),
  )
  const signedIn = useAuth((state) => state.status === 'signed-in')
  const { play, dialog } = useQuickPlay()
  // A quick game against bots of this tab is played again in one press; any other game offers the dialog.
  const [setup] = useState(() => loadSetup(game))
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => heading.current?.focus(), [])

  if (result === null) return null
  const name = (who: number): string => seatName(lookup, who)
  const players = view?.players ?? []
  const teams = view?.house_rules?.teams ?? lookup.game?.house_rules?.teams ?? null
  const { headline, detail } = describeResult(result, seat, name, players, teams, view?.loop_draw)
  const seats = seatOutcomes(result, seat, name, players, teams)
  const kind = endKind(result, seat, players, teams)
  const Icon = ICON[kind]
  // Every seat celebrates a winner: each seat of the winner or the winning team with the burst, even when the last
  // opponent conceded or left, and the others with a banner naming them.
  const winner =
    result === 'Draw' ? null : 'Team' in result ? teamName(teams, result.Team, name) : name(result.Winner)
  const won = seat !== null && winningSeats(result, teams).includes(seat)

  return (
    <PageShell className="flex min-h-0 flex-1 flex-col gap-4 sm:gap-6 sm:py-6">
      <section
        aria-labelledby="over-title"
        data-end={kind}
        className="flex min-h-0 flex-1 flex-col gap-4 sm:[@media(min-height:760px)]:gap-6"
      >
        {winner === null || won ? null : <WinnerBanner name={winner} />}
        {/* The words sit above the burst, so a piece flies behind the headline, never over it. */}
        <header className="isolate flex shrink-0 items-start gap-4">
          {won ? (
            <WinBurst />
          ) : (
            <span className="flex size-12 shrink-0 items-center justify-center rounded-full bg-muted text-foreground">
              <Icon aria-hidden="true" className="size-6" />
            </span>
          )}
          <div data-slot="over-words" className="relative z-10 min-w-0 bg-background">
            <p className="text-sm font-medium text-muted-foreground">{EYEBROW[kind]}</p>
            <h1
              id="over-title"
              ref={heading}
              tabIndex={-1}
              className="text-display font-semibold tracking-tight break-words outline-none"
            >
              {headline}
            </h1>
            {detail === null ? null : <p className="mt-1 text-base text-muted-foreground">{detail}</p>}
          </div>
        </header>
        {seats.length === 0 ? null : (
          // A long table of seats scrolls inside its list, so the headline and the buttons stay in the window.
          <ul
            aria-label="How each seat finished"
            className="surface min-h-0 divide-y overflow-y-auto overscroll-contain"
          >
            {seats.map((entry) => (
              <li
                key={entry.seat}
                className="grid gap-0 px-4 pb-1 text-sm sm:gap-y-1 sm:py-3 sm:grid-cols-[1fr_auto] sm:items-center sm:gap-x-4"
              >
                <span className="flex min-w-0 items-center gap-2">
                  <SeatFace seat={entry.seat} />
                  <span className="shrink-0 text-muted-foreground">Seat {entry.seat + 1}</span>
                  <span className="truncate font-medium">{entry.name}</span>
                  {entry.you ? <Pill>you</Pill> : null}
                  {entry.team === null ? null : <TeamBadge team={entry.team} />}
                </span>
                <span className="-mt-1 text-left sm:mt-0 sm:text-right">
                  <span className={cn(entry.status === 'Winner' && 'font-medium text-success')}>
                    {entry.status}
                  </span>
                  <span className="text-muted-foreground"> · life {entry.life}</span>
                  <TurnTotal ms={players.find((player) => player.seat === entry.seat)?.turn_time_ms} />
                </span>
              </li>
            ))}
          </ul>
        )}
        {signedIn && seat !== null ? (
          // The room of the awards stands from the start: they arrive a moment later and nothing moves.
          <div data-slot="end-awards" className="h-19 shrink-0 sm:h-15">
            <Suspense fallback={null}>
              <EndAwards game={game} nameOf={name} />
            </Suspense>
          </div>
        ) : null}
        {signedIn ? (
          <div data-slot="end-moments" className="h-11 shrink-0">
            <Suspense fallback={null}>
              <EndMoments game={game} teams={teams} nameOf={name} />
            </Suspense>
          </div>
        ) : null}
        <div className="grid shrink-0 grid-cols-2 gap-2 sm:flex sm:flex-wrap sm:gap-3">
          {setup === null ? null : <PlayAgain setup={setup} />}
          <Button
            size="lg"
            variant={setup === null ? 'default' : 'outline'}
            aria-haspopup="dialog"
            className="col-span-2 sm:col-auto"
            onClick={(event) => play(null, event.currentTarget)}
          >
            <BotIcon aria-hidden="true" />
            Quick game
          </Button>
          <Link
            to="/new"
            className={cn(buttonVariants({ size: 'lg', variant: 'outline' }), 'col-span-2 sm:col-auto')}
          >
            <PlusIcon aria-hidden="true" />
            Create another game
          </Link>
          {onReview === undefined || view === null ? null : (
            <Button
              size="lg"
              variant="outline"
              data-slot="review-open"
              className="col-span-2 sm:col-auto"
              onClick={onReview}
            >
              <EyeIcon aria-hidden="true" />
              Look at the table and log
            </Button>
          )}
          <Link
            to="/replay/$gameId"
            params={{ gameId: game }}
            data-slot="replay-open"
            className={cn(buttonVariants({ size: 'lg', variant: 'outline' }))}
          >
            Watch the replay
          </Link>
          <Link to="/" className={cn(buttonVariants({ size: 'lg', variant: 'outline' }))}>
            Back to Play
          </Link>
          {signedIn ? (
            <>
              <Link to="/games" className={cn(buttonVariants({ size: 'lg', variant: 'outline' }))}>
                My games
              </Link>
              <Link to="/stats" className={cn(buttonVariants({ size: 'lg', variant: 'outline' }))}>
                Stats
              </Link>
            </>
          ) : null}
        </div>
      </section>
      {dialog}
    </PageShell>
  )
}

/** A seat's time on its own turns in the list of seats, read aloud in words. */
function TurnTotal({ ms }: { ms: number | undefined }) {
  if (ms === undefined) return null
  return (
    <span data-slot="turn-total" className="text-muted-foreground">
      {' · '}
      <span aria-hidden="true">{formatTurnTime(ms)} on own turns</span>
      <span className="sr-only">{turnTimeText(ms)}</span>
    </span>
  )
}
