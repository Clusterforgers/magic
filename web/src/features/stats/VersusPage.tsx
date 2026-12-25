import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { ChevronRightIcon } from 'lucide-react'
import { Loading } from '@/components/Loading'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { gamesText, turnsText } from '@/features/games/format'
import { usePageTitle } from '@/hooks/usePageTitle'
import { timeSince } from '@/lib/timeSince'
import { listCache } from '@/net/listCache'
import { StatsError, statsApi } from '@/net/stats'
import type { BetweenSide, StatsBetween } from '@/protocol/generated'
import { Face } from './Face'
import { friendOf, PAIR_FROM } from './model'
import type { Circle } from './model'
import { VersusRow } from './parts'
import { NotShown } from './PlayerPage'
import { BackToStats, StatsFailed, StatsFrame } from './StatsFrame'
import type { StatsPageProps } from './StatsFrame'
import { statsKey } from './statsKey'
import { rateText } from './words'

/** One of the two: their face, and the choice of another player for this side. */
function Corner({
  circle,
  user,
  other,
  label,
  onPick,
}: {
  circle: Circle
  user: string
  other: string
  label: string
  onPick: (user: string) => void
}) {
  return (
    <div className="grid min-w-0 justify-items-center gap-2">
      <Link
        to="/stats/$playerId"
        params={{ playerId: user }}
        aria-label={`${user}’s page`}
        className="rounded-full"
      >
        <Face id={user} name={user} className="size-16 text-2xl" />
      </Link>
      <NativeSelect
        aria-label={label}
        value={user}
        className="max-w-36 font-semibold"
        onChange={(event) => onPick(event.target.value)}
      >
        {circle.friends
          .filter((friend) => friend.user !== other)
          .map((friend) => (
            <NativeSelectOption key={friend.user} value={friend.user}>
              {friend.user}
            </NativeSelectOption>
          ))}
      </NativeSelect>
    </div>
  )
}

/** Attacks this many times an even share, and this many of them, say that one goes for the other. */
const AIM_AT = 1.25
const AIM_FROM = 10

/** "ada goes for bela: 190 of 372 attackers, where an even share is 152."; null when the attacks are spread evenly. */
export function aimText(side: BetweenSide, other: string): string | null {
  if (side.attacks < AIM_FROM || side.attacks < side.attacks_even * AIM_AT) return null
  return `${side.user} goes for ${other}: ${side.attacks} of ${side.attacks_all} attackers, where an even share is ${rateText(side.attacks_even)}.`
}

/** "31 games together: ada won 19, bela won 6, neither won 6." */
export function winsText({ games, allied, neither, sides: [left, right] }: StatsBetween): string {
  const parts = [`${left.user} won ${left.wins}`, `${right.user} won ${right.wins}`]
  if (neither > 0) parts.push(`neither won ${neither}`)
  const team = allied === 0 ? '' : ` In ${allied} of them they were on one team.`
  return `${gamesText(games)} together: ${parts.join(', ')}.${team}`
}

function Bars({ between }: { between: StatsBetween }) {
  const [left, right] = between.sides
  const aims = [aimText(left, right.user), aimText(right, left.user)].filter((text) => text !== null)
  return (
    <>
      <p className="text-center text-sm">{winsText(between)}</p>
      <table className="w-full">
        <caption className="sr-only">
          What {left.user} and {right.user} did to each other in {gamesText(between.games)}
        </caption>
        <thead className="sr-only">
          <tr>
            <th scope="col">{left.user}</th>
            <td />
            <th scope="col">{right.user}</th>
          </tr>
        </thead>
        <tbody>
          <VersusRow label="Games won" left={left.wins} right={right.wins} />
          <VersusRow label="Attackers sent at the other" left={left.attacks} right={right.attacks} />
          <VersusRow label="Damage to the other" left={left.damage} right={right.damage} />
          <VersusRow label="Took the other out" left={left.knock_outs} right={right.knock_outs} />
          <VersusRow label="Cards of the other removed" left={left.removal} right={right.removal} />
        </tbody>
      </table>
      {aims.map((text) => (
        <p key={text} className="text-center text-sm">
          {text}
        </p>
      ))}
      {between.games < PAIR_FROM ? (
        <p className="text-center text-sm text-muted-foreground">
          Only {gamesText(between.games)} so far: the next one can turn this around.
        </p>
      ) : null}
    </>
  )
}

function LastGames({ between, now }: { between: StatsBetween; now: number }) {
  const [first] = between.sides
  if (between.recent.length === 0) return null
  return (
    <section aria-labelledby="games-title" className="grid gap-3">
      <h2 id="games-title" className="text-lg font-semibold">
        Their last games
      </h2>
      <ul className="surface divide-y overflow-hidden">
        {between.recent.slice(0, 5).map((game) => (
          <li key={game.game}>
            <Link
              to="/replay/$gameId"
              params={{ gameId: game.game }}
              className="flex items-center gap-3 px-4 py-2 text-sm hover:bg-accent focus-visible:-outline-offset-2"
            >
              <span className="grid min-w-0 flex-1">
                <span className="font-medium">
                  {game.won ? `${first.user} won` : `${first.user} came ${placeText(game.place)}`}
                </span>
                <span className="text-muted-foreground">
                  {game.seats} players, {turnsText(game.turns)}, {timeSince(game.date, now)}
                </span>
              </span>
              <span className="text-muted-foreground">Replay</span>
              <ChevronRightIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
            </Link>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** "2nd", "3rd", "4th", "11th". */
export function placeText(place: number): string {
  const teen = place % 100 >= 11 && place % 100 <= 13
  const end = teen ? 'th' : (['th', 'st', 'nd', 'rd'][place % 10] ?? 'th')
  return `${place}${end}`
}

/** `/stats/$playerId/vs/$otherId`: two players against each other, each of whom can be changed in place. */
export function VersusPage({
  user,
  other,
  api = statsApi,
  clock = Date.now,
}: StatsPageProps & { user: string; other: string }) {
  usePageTitle(`${user} against ${other} · Stats`)
  const navigate = useNavigate()
  const status = useAuth((state) => state.status)
  const account = useAuth((state) => state.user?.id ?? '')
  const query = useQuery(
    {
      queryKey: statsKey(account, 'between', user, other),
      queryFn: () =>
        // Two who never finished a game together answer 404, which is an answer and no failure.
        api.between(user, other).catch((error: unknown) => {
          if (error instanceof StatsError && error.status === 404) return null
          throw error
        }),
      enabled: status === 'signed-in' && user !== other,
    },
    listCache,
  )
  return (
    <StatsFrame api={api} width="page">
      {(circle) => {
        if (friendOf(circle, user) === undefined || friendOf(circle, other) === undefined || user === other)
          return <NotShown />
        const open = (playerId: string, otherId: string): void =>
          void navigate({ to: '/stats/$playerId/vs/$otherId', params: { playerId, otherId }, replace: true })
        const between = query.data
        const none = between === null || between?.games === 0
        return (
          <>
            <BackToStats />
            <section aria-labelledby="versus-title" className="surface grid gap-4 p-4 sm:p-6">
              <h1 id="versus-title" className="text-center font-display text-2xl font-bold break-words">
                {user} against {other}
              </h1>
              <div className="grid grid-cols-2 gap-4">
                <Corner
                  circle={circle}
                  user={user}
                  other={other}
                  label="First player"
                  onPick={(next) => open(next, other)}
                />
                <Corner
                  circle={circle}
                  user={other}
                  other={user}
                  label="Second player"
                  onPick={(next) => open(user, next)}
                />
              </div>
              {none ? (
                <p className="text-center text-sm text-muted-foreground">
                  These two have not finished a game together yet.
                </p>
              ) : between !== undefined ? (
                <Bars between={between} />
              ) : query.isError ? (
                <StatsFailed
                  error={query.error}
                  busy={query.isFetching}
                  onRetry={() => void query.refetch()}
                />
              ) : (
                <Loading label="Loading their games…" className="min-h-72">
                  <Skeleton className="h-72" />
                </Loading>
              )}
            </section>
            {between === undefined || between === null || none ? null : (
              <LastGames between={between} now={clock()} />
            )}
          </>
        )
      }}
    </StatsFrame>
  )
}
