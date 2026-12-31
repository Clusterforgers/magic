import { Link } from '@tanstack/react-router'
import { ChevronRightIcon, MedalIcon, PlusIcon } from 'lucide-react'
import { EmptyState } from '@/components/EmptyState'
import { buttonVariants } from '@/components/ui/button'
import { gamesText, joinNames, turnsText } from '@/features/games/format'
import { usePageTitle } from '@/hooks/usePageTitle'
import { timeSince } from '@/lib/timeSince'
import { cn } from '@/lib/utils'
import type { GameStats, StatsRival } from '@/protocol/generated'
import { anchor } from '@/features/learn/anchors'
import { AttackTable } from './AttackTable'
import { awardsOf } from './awards'
import { Face } from './Face'
import { toughest } from './model'
import type { Circle, Friend } from './model'
import { AwardList, RecordList } from './parts'
import { PlayerCard } from './PlayerCard'
import { StatsFrame } from './StatsFrame'
import type { StatsPageProps } from './StatsFrame'
import { titlesOf } from './titles'
import { isKnownRecord } from './words'

/** The latest game: who won, who was there and what was special about it. */
function LastGame({ game, you, now }: { game: GameStats; you: string; now: number }) {
  const name = (seat: { user?: string; name: string }): string =>
    seat.user === you ? 'You' : (seat.user ?? seat.name)
  const winners = game.seats.filter((seat) => seat.place === 1).map(name)
  const others = game.seats.filter((seat) => seat.place !== 1).map(name)
  const drawn = others.length === 0
  const awards = awardsOf(game)
  return (
    <section aria-labelledby="last-title" className="surface grid gap-3 p-4">
      <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <div className="grid min-w-0 gap-1">
          <p className="text-sm text-muted-foreground">Last game, {timeSince(game.date, now)}</p>
          <h2 id="last-title" className="font-display text-xl font-bold wrap-anywhere sm:text-2xl">
            {drawn ? 'Nobody won' : `${joinNames(winners)} won`} after {turnsText(game.turns)}
          </h2>
          <p className="text-sm text-muted-foreground">
            {drawn ? `At the table: ${joinNames(winners)}` : `Against ${joinNames(others)}`}
          </p>
        </div>
        <Link
          to="/replay/$gameId"
          params={{ gameId: game.game }}
          className={buttonVariants({ variant: 'outline' })}
        >
          Watch the replay
        </Link>
      </div>
      {awards.length === 0 ? null : (
        <AwardList
          awards={awards}
          nameOf={(seat) => {
            const at = game.seats.find((one) => one.seat === seat)
            return at === undefined ? '' : name(at)
          }}
        />
      )}
    </section>
  )
}

/** One friend in the list of the viewer's games: the whole row opens the two against each other. */
function RivalRow({ you, rival, hardest }: { you: string; rival: StatsRival; hardest: boolean }) {
  return (
    <li>
      <Link
        to="/stats/$playerId/vs/$otherId"
        params={{ playerId: you, otherId: rival.user }}
        className="flex items-center gap-3 px-4 py-2 text-sm hover:bg-accent focus-visible:-outline-offset-2"
      >
        <Face id={rival.user} name={rival.user} />
        <span className="grid min-w-0 flex-1">
          <span className="flex flex-wrap items-center gap-x-2">
            <span className="truncate text-base font-semibold">{rival.user}</span>
            {hardest ? <span className="font-medium text-primary">beats you the most</span> : null}
          </span>
          <span className="text-muted-foreground">
            {hardest
              ? `won ${rival.losses} of your ${gamesText(rival.games)}`
              : `${gamesText(rival.games)} together`}
          </span>
        </span>
        <ChevronRightIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
      </Link>
    </li>
  )
}

/**
 * You against each friend, most games first; the one who beats you most says so. The other scores wait on the page of
 * the two, so that nobody meets a list of their losses.
 */
function Rivals({ you, circle }: { you: Friend; circle: Circle }) {
  const { rivals } = you.stats
  const hardest = toughest(you.stats)?.user
  const [one, other] = circle.friends.filter((friend) => !friend.you && friend.stats.games > 0)
  if (rivals.length === 0) return null
  return (
    <section aria-labelledby="rivals-title" {...anchor('stats.rivals')} className="grid gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="rivals-title" className="text-lg font-semibold">
          You against…
        </h2>
        {one === undefined || other === undefined ? null : (
          <Link
            to="/stats/$playerId/vs/$otherId"
            params={{ playerId: one.user, otherId: other.user }}
            className={buttonVariants({ variant: 'outline', size: 'sm' })}
          >
            Compare any two players
          </Link>
        )}
      </div>
      <ul className="surface divide-y overflow-hidden">
        {rivals.map((rival) => (
          <RivalRow key={rival.user} you={you.user} rival={rival} hardest={rival.user === hardest} />
        ))}
      </ul>
    </section>
  )
}

/** What will be here and how to get there, before the first finished game with a friend. */
function NoGames({ you }: { you: Friend | undefined }) {
  const bots = you?.stats.games_by_kind.bots ?? 0
  return (
    <>
      <EmptyState
        icon={MedalIcon}
        mark={anchor('stats.empty')}
        title={bots > 0 ? 'No games with friends yet' : 'No finished games yet'}
        action={
          <>
            <Link to="/new" className={buttonVariants()}>
              <PlusIcon aria-hidden="true" />
              Create a game
            </Link>
            <Link to="/" className={cn(buttonVariants({ variant: 'outline' }))}>
              Find an open game
            </Link>
          </>
        }
      >
        Finish a game with a friend, and this page tells who hits hardest, who goes for whom and how each of
        you likes to play.
      </EmptyState>
      {you === undefined || bots === 0 ? null : (
        <p className="text-sm">
          You finished {gamesText(bots)} against bots, which are counted apart.{' '}
          <Link
            to="/stats/$playerId"
            params={{ playerId: you.user }}
            search={{ games: 'bots' }}
            className="font-medium underline underline-offset-4"
          >
            See how you play against bots
          </Link>
        </p>
      )}
    </>
  )
}

/** Games that have ended and are still being counted. */
export function Waiting({ count }: { count: number }) {
  return count === 0 ? null : (
    <p role="status" className="text-sm text-muted-foreground">
      {count === 1 ? 'One more game is' : `${count} more games are`} still being counted.
    </p>
  )
}

/** `/stats`: the last game, a card for every friend, you against each of them, who hits whom and the records. */
export function CirclePage({ api, clock = Date.now }: StatsPageProps) {
  usePageTitle('Stats')
  return (
    <StatsFrame api={api}>
      {(circle: Circle) => {
        const now = clock()
        const you = circle.friends.find((friend) => friend.you)
        const played = circle.friends.filter((friend) => friend.stats.games > 0)
        const titles = titlesOf(circle.friends)
        return (
          <>
            <header className="grid gap-1">
              <h1 className="text-2xl font-semibold tracking-tight">Stats</h1>
              {played.length === 0 ? null : (
                <p className="text-sm text-muted-foreground">
                  You and the friends you finished games with. Games against bots alone are counted apart.
                </p>
              )}
              <Waiting count={you?.stats.waiting ?? 0} />
            </header>
            {played.length === 0 ? <NoGames you={you} /> : null}
            {circle.last === null || you === undefined ? null : (
              <LastGame game={circle.last} you={you.user} now={now} />
            )}
            {played.length === 0 ? null : (
              <section aria-labelledby="players-title" {...anchor('stats.players')} className="grid gap-3">
                <h2 id="players-title" className="text-lg font-semibold">
                  How everybody plays
                </h2>
                <ul className="grid gap-3 sm:grid-cols-2 sm:gap-4 lg:grid-cols-3">
                  {played.map((friend) => {
                    const title = titles.get(friend.user)
                    return title === undefined ? null : (
                      <li key={friend.user} className="grid grid-cols-[minmax(0,1fr)]">
                        <PlayerCard friend={friend} title={title} />
                      </li>
                    )
                  })}
                </ul>
                {circle.more.length === 0 ? null : (
                  <p className="text-sm text-muted-foreground">
                    Also at your tables: {joinNames(circle.more.map((player) => player.user))}.
                  </p>
                )}
              </section>
            )}
            {played.length === 0 ? null : (
              <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-6 sm:gap-8 lg:grid-cols-2">
                {you === undefined ? null : <Rivals you={you} circle={circle} />}
                <AttackTable circle={circle} />
              </div>
            )}
            {circle.records.filter(isKnownRecord).length === 0 ? null : (
              <section aria-labelledby="records-title" className="grid gap-3">
                <h2 id="records-title" className="text-lg font-semibold">
                  Records
                </h2>
                <RecordList records={circle.records} now={now} />
              </section>
            )}
          </>
        )
      }}
    </StatsFrame>
  )
}
