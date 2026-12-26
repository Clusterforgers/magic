import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRightIcon, UserXIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { buttonVariants } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { ColourPips } from '@/features/delves/CommanderArt'
import { gamesText } from '@/features/games/format'
import { usePageTitle } from '@/hooks/usePageTitle'
import { cn } from '@/lib/utils'
import { listCache } from '@/net/listCache'
import { statsApi } from '@/net/stats'
import type { PlayerStats, StatKey, StatsGames, StatsRival } from '@/protocol/generated'
import { BestMoments } from './BestMoments'
import { Waiting } from './CirclePage'
import { Face } from './Face'
import { deckName, evenShare, figureOf, friendOf, hunter, mainDeck, perGame, target } from './model'
import type { Friend } from './model'
import { StyleScale } from './parts'
import { PlayerArt } from './PlayerCard'
import { BackToStats, StatsFailed, StatsFrame } from './StatsFrame'
import type { StatsPageProps } from './StatsFrame'
import { statsKey } from './statsKey'
import { isKnownStyle } from './styles'
import { flavourOf, titlesOf } from './titles'
import type { Title } from './titles'
import { lettersOf, ofGames, rateText } from './words'

/** The kinds of games in the order of their buttons. */
const KINDS: readonly { kind: StatsGames; label: string }[] = [
  { kind: 'people', label: 'People' },
  { kind: 'bots', label: 'Bots' },
  { kind: 'delves', label: 'Delves' },
]

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section aria-labelledby={id} className="grid grid-cols-[minmax(0,1fr)] content-start gap-3">
      <h2 id={id} className="text-lg font-semibold">
        {title}
      </h2>
      {children}
    </section>
  )
}

/** The top of a player's page: their card laid wide. */
function Head({ friend, title }: { friend: Friend; title: Title }) {
  const deck = mainDeck(friend.stats)
  const flavour = title.id === 'new' ? null : flavourOf(friend.stats, title)
  return (
    <header className="surface grid overflow-hidden sm:grid-cols-[14rem_minmax(0,1fr)]">
      <PlayerArt stats={friend.stats} className="h-24 sm:h-full sm:min-h-44" />
      <div className="grid content-center gap-2 p-4 sm:p-6">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h1 className="font-display text-display font-bold break-all">{friend.user}</h1>
          {deck === undefined ? null : <ColourPips colours={lettersOf(deck.colors)} size="md" />}
        </div>
        <p className="text-base font-semibold">
          <span className="font-normal text-muted-foreground">Legendary Player —</span> {title.title}
        </p>
        <p className="text-sm">{title.why}</p>
        {flavour === null ? null : <p className="text-sm text-muted-foreground italic">{flavour}</p>}
      </div>
    </header>
  )
}

/** With people, against bots, Delves: a link for each kind the player has games of; one kind needs no choice. */
function KindLinks({ user, stats, kind }: { user: string; stats: PlayerStats; kind: StatsGames }) {
  const kinds = KINDS.filter((one) => one.kind === kind || (stats.games_by_kind[one.kind] ?? 0) > 0)
  if (kinds.length < 2) return null
  return (
    <nav aria-label="Which games" className="flex flex-wrap gap-2">
      {kinds.map((one) => (
        <Link
          key={one.kind}
          to="/stats/$playerId"
          params={{ playerId: user }}
          search={one.kind === 'people' ? {} : { games: one.kind }}
          replace
          aria-current={one.kind === kind ? 'page' : undefined}
          className={cn(
            buttonVariants({ variant: 'outline' }),
            'aria-[current=page]:border-primary aria-[current=page]:font-semibold',
          )}
        >
          {one.label}
          <span className="text-muted-foreground tabular-nums">{stats.games_by_kind[one.kind] ?? 0}</span>
        </Link>
      ))}
    </nav>
  )
}

function Style({ friend, stats }: { friend: Friend; stats: PlayerStats }) {
  const { needed } = stats.style
  const axes = stats.style.axes.filter(isKnownStyle)
  return (
    <Section id="style-title" title={friend.you ? 'How you play' : `How ${friend.user} plays`}>
      <div className="surface p-4">
        {axes.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            This shows from {needed} games on. {gamesText(stats.games)} so far.
          </p>
        ) : (
          <ul className="grid gap-5 sm:grid-cols-2 sm:gap-x-8">
            {axes.map((axis) => (
              <StyleScale key={axis.key} axis={axis} />
            ))}
          </ul>
        )}
      </div>
    </Section>
  )
}

/** The rows of "In a usual game", in reading order. */
const NUMBERS: readonly { key: StatKey; label: string }[] = [
  { key: 'attacks', label: 'Attackers sent' },
  { key: 'damage_to_players', label: 'Damage to players' },
  { key: 'biggest_hit', label: 'Biggest hit' },
  { key: 'creature_spells', label: 'Creatures cast' },
  { key: 'tokens', label: 'Tokens made' },
  { key: 'removal', label: 'Cards of others removed' },
  { key: 'counterspells', label: 'Spells countered' },
  { key: 'extra_cards', label: 'Extra cards drawn' },
  { key: 'life_gained', label: 'Life gained' },
]

function Numbers({ friend, stats }: { friend: Friend; stats: PlayerStats }) {
  const rows = NUMBERS.flatMap(({ key, label }) => {
    const figure = figureOf(stats, key)
    return figure === undefined ? [] : [{ key, label, figure }]
  })
  if (rows.length === 0) return null
  const compared = rows.some(({ figure }) => figure.others !== undefined)
  return (
    <Section id="numbers-title" title="In a usual game">
      <div className="surface px-4 py-1">
        <table className="w-full text-sm">
          <thead className="text-xs text-muted-foreground">
            <tr className="border-b">
              <td />
              <th scope="col" className="max-w-24 truncate py-2 pl-3 text-right font-medium">
                {friend.you ? 'You' : friend.user}
              </th>
              {compared ? (
                <th scope="col" className="py-2 pl-3 text-right font-medium">
                  Others
                </th>
              ) : null}
              <th scope="col" className="py-2 pl-3 text-right font-medium">
                Most ever
              </th>
            </tr>
          </thead>
          <tbody className="divide-y">
            {rows.map(({ key, label, figure }) => (
              <tr key={key}>
                <th scope="row" className="py-2 text-left font-normal">
                  {label}
                </th>
                <td className="py-2 pl-3 text-right font-semibold tabular-nums">
                  {rateText(perGame(figure))}
                </td>
                {compared ? (
                  <td className="py-2 pl-3 text-right text-muted-foreground tabular-nums">
                    {figure.others === undefined ? '–' : rateText(figure.others)}
                  </td>
                ) : null}
                <td className="py-2 pl-3 text-right text-muted-foreground tabular-nums">{figure.best}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Section>
  )
}

/** Whom a player hits hardest and who hits them hardest. */
function Aim({ stats }: { stats: PlayerStats }) {
  const prey = target(stats)
  const foe = hunter(stats)
  if (prey === null && foe === null) return null
  const rate = (rival: StatsRival, damage: number, attacks: number): string =>
    `${rateText(damage / rival.games)} damage and ${rateText(attacks / rival.games)} attackers a game`
  return (
    <Section id="aim-title" title="Who hits whom">
      <ul className="surface divide-y text-sm">
        {prey === null ? null : (
          <li className="px-4 py-3">
            Hits <strong className="font-semibold">{prey.user}</strong> the hardest:{' '}
            {rate(prey, prey.damage_to, prey.attacks_to)}.
          </li>
        )}
        {foe === null ? null : (
          <li className="px-4 py-3">
            Is hit by <strong className="font-semibold">{foe.user}</strong> the hardest:{' '}
            {rate(foe, foe.damage_from, foe.attacks_from)}.
          </li>
        )}
      </ul>
    </Section>
  )
}

/** Wins stand on the viewer's own page alone, and an even share only where they reach it (docs/player-stats.md, Words). */
function Games({ friend, stats }: { friend: Friend; stats: PlayerStats }) {
  const fair = evenShare(stats)
  const decks = stats.decks.slice(0, 3)
  return (
    <Section id="games-title" title={friend.you ? 'Your games' : 'Games'}>
      <dl className="surface grid divide-y text-sm">
        {friend.you ? (
          <div className="flex flex-wrap justify-between gap-x-4 px-4 py-3">
            <dt className="text-muted-foreground">Won</dt>
            <dd className="font-semibold">{ofGames(stats.wins, stats.games)}</dd>
            {stats.wins > fair && stats.games >= stats.style.needed ? (
              <dd className="w-full text-xs text-muted-foreground">
                At tables of this size an even share would be {rateText(fair)}.
              </dd>
            ) : null}
          </div>
        ) : (
          <div className="flex justify-between gap-4 px-4 py-3">
            <dt className="text-muted-foreground">Finished</dt>
            <dd className="font-semibold">{gamesText(stats.games)}</dd>
          </div>
        )}
        {decks.map((deck, index) => (
          <div
            key={`${deckName(deck) ?? ''}-${deck.last_played}`}
            className="flex justify-between gap-4 px-4 py-3"
          >
            <dt className="flex min-w-0 flex-wrap items-center gap-x-2">
              <span className="sr-only">Deck {index + 1}: </span>
              {deckName(deck) ?? 'A deck of their own'}
              <ColourPips colours={lettersOf(deck.colors)} />
            </dt>
            <dd className="shrink-0 text-muted-foreground">{gamesText(deck.games)}</dd>
          </div>
        ))}
      </dl>
    </Section>
  )
}

function Against({ friend, you }: { friend: Friend; you: string | undefined }) {
  const { rivals } = friend.stats
  if (rivals.length === 0) return null
  return (
    <Section id="against-title" title={friend.you ? 'You against…' : `${friend.user} against…`}>
      <ul className="surface divide-y overflow-hidden">
        {rivals.map((rival) => (
          <li key={rival.user}>
            <Link
              to="/stats/$playerId/vs/$otherId"
              params={{ playerId: friend.user, otherId: rival.user }}
              className="flex min-h-12 items-center gap-3 px-4 py-2 text-sm hover:bg-accent focus-visible:-outline-offset-2"
            >
              <Face id={rival.user} name={rival.user} className="size-8 text-base" />
              <span className="min-w-0 flex-1 truncate font-medium">
                {rival.user === you ? 'You' : rival.user}
              </span>
              <span className="text-muted-foreground">{gamesText(rival.games)}</span>
              <ChevronRightIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
            </Link>
          </li>
        ))}
      </ul>
    </Section>
  )
}

/** The numbers of one kind of games. */
function Numbered({
  friend,
  stats,
  you,
  best,
}: {
  friend: Friend
  stats: PlayerStats
  you: string | undefined
  /** Their best moments, which are read apart. */
  best: ReactNode
}) {
  const between = stats.kind === 'people'
  return (
    <>
      <Waiting count={stats.waiting} />
      <Style friend={friend} stats={stats} />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-6 sm:grid-cols-2">
        <Numbers friend={friend} stats={stats} />
        <div className="grid grid-cols-[minmax(0,1fr)] content-start gap-6">
          {between ? <Aim stats={stats} /> : null}
          <Games friend={friend} stats={stats} />
        </div>
      </div>
      {best}
      {between ? <Against friend={friend} you={you} /> : null}
    </>
  )
}

/** Reads the numbers against bots or in Delves, which the circle does not hold. */
function OtherKind({
  api,
  friend,
  kind,
  best,
}: {
  api: typeof statsApi
  friend: Friend
  kind: StatsGames
  best: ReactNode
}) {
  const account = useAuth((state) => state.user?.id ?? '')
  const query = useQuery(
    {
      queryKey: statsKey(account, 'player', friend.user, kind),
      queryFn: () => api.player(friend.user, kind),
    },
    listCache,
  )
  if (query.data !== undefined)
    return <Numbered friend={friend} stats={query.data} you={undefined} best={best} />
  if (query.isError)
    return <StatsFailed error={query.error} busy={query.isFetching} onRetry={() => void query.refetch()} />
  return (
    <Loading label="Loading these games…">
      <Skeleton className="h-64" />
    </Loading>
  )
}

/** `/stats/$playerId`: how one player likes to play, their usual game, whom they hit and everyone they met. */
export function PlayerPage({
  user,
  kind = 'people',
  api = statsApi,
  clock = Date.now,
}: StatsPageProps & { user: string; kind?: StatsGames }) {
  usePageTitle(`${user} · Stats`)
  return (
    <StatsFrame api={api} width="page">
      {(circle) => {
        const friend = friendOf(circle, user)
        const title = titlesOf(circle.friends).get(user)
        if (friend === undefined || title === undefined) return <NotShown />
        const best = (
          <BestMoments
            api={api}
            user={user}
            kind={kind}
            title={friend.you ? 'Your best moments' : 'Best moments'}
            now={clock()}
          />
        )
        return (
          <>
            <BackToStats />
            <Head friend={friend} title={title} />
            <KindLinks user={user} stats={friend.stats} kind={kind} />
            {kind === 'people' ? (
              <Numbered
                friend={friend}
                stats={friend.stats}
                you={circle.friends.find((one) => one.you)?.user}
                best={best}
              />
            ) : (
              <OtherKind key={kind} api={api} friend={friend} kind={kind} best={best} />
            )}
          </>
        )
      }}
    </StatsFrame>
  )
}

/** A friend who hides their stats and somebody the viewer never met look the same, so the page tells neither apart. */
export function NotShown() {
  return (
    <>
      <BackToStats />
      <EmptyState as="h1" icon={UserXIcon} title="No stats to see here">
        You see players you have finished a game with, unless they keep their stats to themselves.
      </EmptyState>
    </>
  )
}
