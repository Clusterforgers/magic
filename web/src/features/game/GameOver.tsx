import { Link } from '@tanstack/react-router'
import {
  BotIcon,
  EyeIcon,
  FlagIcon,
  HandshakeIcon,
  HistoryIcon,
  PencilIcon,
  PlusIcon,
  SwordsIcon,
  TrophyIcon,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { useFitWindow } from '@/components/appChrome'
import { lazyPart } from '@/features/table/lazyPart'
import { PageShell } from '@/components/PageShell'
import { Pill } from '@/components/Pill'
import { TeamBadge } from '@/components/TeamBadge'
import { Button, buttonVariants } from '@/components/ui/button'
import { useAuth } from '@/features/auth/context'
import { LobbyChat } from '@/features/chat/LobbyChat'
import { noteHeldAtEnd, playedDeck } from '@/features/again/playedDeck'
import type { PlayedDeck } from '@/features/again/playedDeck'
import { saveLastTable } from '@/features/again/lastTable'
import { TableAgain } from '@/features/again/TableAgain'
import { WatchNext } from '@/features/again/WatchNext'
import { peopleBeside } from '@/features/again/words'
import { PlayAgain } from '@/features/quickplay/PlayAgain'
import { loadSetup } from '@/features/quickplay/quickPlay'
import { useQuickPlay } from '@/features/quickplay/useQuickPlay'
import { formatTurnTime, turnTimeText } from '@/lib/turnTime'
import { teamName, winningSeats } from '@/lib/teams'
import { cn } from '@/lib/utils'
import { api as sharedApi } from '@/net/api'
import type { Api } from '@/net/api'
import { useGame, usePlay } from './gameContext'
import { playedSeat } from '@/play/store'
import { describeResult, endKind, seatOutcomes } from './outcome'
import type { EndKind } from './outcome'
import { SeatFace } from './SeatFace'
import { seatName } from './useGameInfo'
import { WinBurst, WinnerBanner } from './WinBurst'

// The awards load after the result is drawn, so the game's own code does not carry them.
const AWARDS = lazyPart(() => import('@/features/stats/EndAwards').then((module) => module.EndAwards))

const MOMENTS = lazyPart(() => import('@/features/replay/EndMoments').then((module) => module.EndMoments))

const INVITE = lazyPart(() => import('@/features/reads/ShareInvite').then((module) => module.ShareInvite))

/** The picture of each ending: a trophy for a win, crossed swords for a loss, a handshake, a flag for a concession. */
const ICON: Record<EndKind, LucideIcon> = {
  won: TrophyIcon,
  lost: SwordsIcon,
  drawn: HandshakeIcon,
  conceded: FlagIcon,
}

/** In a low window the looks back stand under the ways on, which would be out of sight below them. */
const BELOW_IN_LOW = '[@media(max-height:500px)]:order-1'

/** The small line above the headline; a concession and a seat that left say so here as well as in the sentence. */
const EYEBROW: Record<EndKind, string> = {
  won: 'Game over',
  lost: 'Game over',
  drawn: 'Game over',
  conceded: 'Game over · Conceded',
}

/**
 * The end of the game: who won and how, how each seat finished, the awards of the game for an account that
 * played it, its best moments in the replay, and the ways on: the same quick game again, the same table again after a
 * game with others, or a quick game and a new one for a watcher and after a tournament match, then the looks back and the Play page, and last the reader's share of the week (`ShareInvite`). The main navigation has the other pages. `onReview` adds a button that closes the result for a look at the final table and log (see
 * `ReviewBar`). The table's talk goes on above them in one row (`LobbyChat`). The page fits the window under the header; only the list of seats scrolls, so the headline and the
 * buttons stay in view at any size. In a low window (a phone on its side) the page scrolls: the talk and the ways on
 * come first, then the seats in full.
 */
export function GameOver({
  onReview,
  api = sharedApi,
  token,
  watch = false,
}: {
  onReview?: () => void
  /** The client that opens the table again. */
  api?: Pick<Api, 'nextGame' | 'nextToWatch' | 'playAgain'>
  /** The token of this page's seat; left out for a seat of the signed-in session. */
  token?: string
  /** The page watched the game and holds no seat. */
  watch?: boolean
}) {
  useFitWindow()
  const { game, lookup } = useGame()
  const { result, seat, view } = usePlay(
    useShallow((state) => ({ result: state.result, seat: playedSeat(state), view: state.view })),
  )
  const signedIn = useAuth((state) => state.status === 'signed-in')
  const signedOut = useAuth((state) => state.status === 'signed-out')
  const { play, dialog } = useQuickPlay()
  // A quick game against bots of this tab is played again in one press; any other game offers the dialog.
  const [setup] = useState(() => {
    const quick = loadSetup(game)
    return quick?.choice.against === 'bots' ? quick : null
  })
  // The friends' next game is what a watcher came for: the quick game gives way to it.
  const [friends, setFriends] = useState(false)
  const found = useCallback(() => setFriends(true), [])
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => heading.current?.focus(), [])
  // A table with others meets again. A tournament says who plays whom next, and a watcher sat at no table.
  const meets =
    lookup.game?.from === undefined &&
    setup === null &&
    seat !== null &&
    !watch &&
    lookup.game?.tournament_match !== true
  // A game played on from a replay goes back to its moment, for another try.
  const from = lookup.game?.from
  const others = peopleBeside(lookup.game?.seats ?? [], seat)
  const company = others.join('\n')
  useEffect(() => {
    if (meets && company !== '') saveLastTable({ game, token, others: company.split('\n'), at: Date.now() })
  }, [meets, company, game, token])

  const [deck] = useState(() => (watch || lookup.game?.from !== undefined ? null : playedDeck(game)))
  useEffect(() => {
    if (deck !== null && view !== null && seat !== null && result !== null) noteHeldAtEnd(game, view, seat)
  }, [deck, game, result, seat, view])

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
          // A long table of seats scrolls inside its list, so the headline and the buttons stay in the window. A phone
          // keeps four seats whole: there the page scrolls to the looks back, and Play again stays in the window.
          <ul
            aria-label="How each seat finished"
            className={cn(
              'surface min-h-0 divide-y overflow-y-auto overscroll-contain [@media(max-height:500px)]:shrink-0',
              seats.length > 4 ? 'max-sm:min-h-58' : 'max-sm:shrink-0',
              BELOW_IN_LOW,
            )}
          >
            {seats.map((entry) => (
              <li
                key={entry.seat}
                className="grid gap-0 px-4 pb-1 text-sm sm:gap-y-1 sm:py-3 sm:grid-cols-[minmax(45%,1fr)_auto] sm:items-center sm:gap-x-4"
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
        {seat !== null && !watch && from === undefined ? (
          // The room of the awards stands from the start: they arrive a moment later and nothing moves.
          <div data-slot="end-awards" className={cn('h-19 shrink-0 sm:h-15', BELOW_IN_LOW)}>
            <AWARDS.Part game={game} nameOf={name} token={signedIn ? undefined : token} />
          </div>
        ) : null}
        {signedIn ? (
          <div data-slot="end-moments" className={cn('h-11 shrink-0', BELOW_IN_LOW)}>
            <MOMENTS.Part game={game} teams={teams} nameOf={name} />
          </div>
        ) : null}
        {company === '' || from !== undefined || setup !== null ? null : (
          <div className="shrink-0">
            <LobbyChat />
          </div>
        )}
        <div className="flex shrink-0 flex-wrap items-center gap-2 sm:gap-3">
          {watch && signedIn ? (
            <WatchNext
              api={api}
              game={game}
              players={peopleBeside(lookup.game?.seats ?? [], null)}
              onFound={found}
            />
          ) : null}
          {from !== undefined && !watch ? (
            <Link
              to="/replay/$gameId"
              params={{ gameId: from.game }}
              search={{ step: from.step + 1 }}
              data-slot="try-again"
              className={cn(buttonVariants({ size: 'lg' }), 'max-sm:w-full')}
            >
              <HistoryIcon aria-hidden="true" />
              Back to that turn
            </Link>
          ) : meets ? (
            <TableAgain api={api} finished={{ game, token }} others={others} />
          ) : setup === null ? (
            <>
              <Button
                size="lg"
                variant={friends ? 'outline' : 'default'}
                aria-haspopup="dialog"
                className="max-sm:w-full"
                onClick={(event) => play(null, event.currentTarget)}
              >
                <BotIcon aria-hidden="true" />
                Quick game
              </Button>
              <Link
                to="/new"
                className={cn(buttonVariants({ size: 'lg', variant: 'outline' }), 'max-sm:w-full')}
              >
                <PlusIcon aria-hidden="true" />
                Create another game
              </Link>
            </>
          ) : (
            <PlayAgain setup={setup} onChoose={(from) => play(null, from)} />
          )}
          {/* The looks back stand under the ways to the next game; the pages of the bar above are not said again. */}
          <div className="flex basis-full flex-wrap gap-2 sm:gap-3">
            {onReview === undefined || view === null ? null : (
              <Button variant="outline" data-slot="review-open" className="max-sm:w-full" onClick={onReview}>
                <EyeIcon aria-hidden="true" />
                Look at the table and log
              </Button>
            )}
            {deck === null ? null : <ChangeDeck deck={deck} signedIn={signedIn} />}
            {signedOut ? (
              // A replay asks for an account, so the button says it before the press.
              <Link
                to="/login"
                search={{ next: `/replay/${encodeURIComponent(game)}` }}
                data-slot="replay-open"
                className={cn(buttonVariants({ variant: 'outline' }), 'max-sm:flex-1')}
              >
                Sign in for the replay
              </Link>
            ) : (
              <Link
                to="/replay/$gameId"
                params={{ gameId: game }}
                data-slot="replay-open"
                className={cn(buttonVariants({ variant: 'outline' }), 'max-sm:flex-1')}
              >
                Watch the replay
              </Link>
            )}
            <Link to="/" className={cn(buttonVariants({ variant: 'outline' }), 'max-sm:flex-1')}>
              Back to Play
            </Link>
          </div>
        </div>
        {/* The last thing under the ways on, so its arrival moves none of them. */}
        {signedIn && !watch ? <INVITE.Part className="shrink-0" /> : null}
      </section>
      {dialog}
    </PageShell>
  )
}

/** The way from a game to the deck it was played with: an own deck in the builder, a precon on its page. */
function ChangeDeck({ deck, signedIn }: { deck: PlayedDeck; signedIn: boolean }) {
  const words = (
    <>
      <PencilIcon aria-hidden="true" />
      Change this deck
    </>
  )
  const look = {
    'data-slot': 'tune-deck',
    className: cn(buttonVariants({ variant: 'outline' }), 'max-sm:flex-1'),
  }
  if (deck.id.startsWith('precon:'))
    return (
      <Link to="/precons" search={{ deck: deck.id.slice('precon:'.length) }} {...look}>
        {words}
      </Link>
    )
  return signedIn ? (
    <Link to="/decks/$deckId" params={{ deckId: deck.id }} {...look}>
      {words}
    </Link>
  ) : null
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
