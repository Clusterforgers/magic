/** Three directions for the stats page over the made-up circle (docs/player-stats.md, Three directions). */
import { ColourPips } from '@/features/delves/CommanderArt'
import type { StatsApi } from '@/net/stats'
import { cn } from '@/lib/utils'
import { awardsOf } from '../awards'
import { Face } from '../Face'
import { figureOf, friendOf, mainDeck, perGame, target, toughest } from '../model'
import type { Circle, Friend } from '../model'
import { VersusRow } from '../parts'
import { PlayerArt } from '../PlayerCard'
import { StatsFrame } from '../StatsFrame'
import { flavourOf, titlesOf } from '../titles'
import type { Title } from '../titles'
import { isKnownRecord, lettersOf, ofGames, rateText, RECORDS, recordText } from '../words'

function MagicCard({ friend, title }: { friend: Friend; title: Title }) {
  const { stats, user } = friend
  const prey = target(stats)
  const flavour = flavourOf(stats, title)
  const [attacks, life] = (['attacks', 'life_gained'] as const).map((key) => figureOf(stats, key))
  return (
    <article className="grid content-start gap-2 rounded-xl border-4 border-card-back-edge bg-raised p-2 ring-1 ring-brass">
      <header className="flex items-center justify-between rounded-md border border-brass/60 bg-surface px-2 py-1">
        <h2 className="font-display text-base font-bold">{user}</h2>
        <ColourPips colours={lettersOf(mainDeck(stats)?.colors ?? [])} />
      </header>
      <PlayerArt stats={stats} className="h-28 rounded-sm" />
      <p className="rounded-md border border-brass/60 bg-surface px-2 py-1 text-xs font-semibold">
        Legendary Player — {title.title}
      </p>
      <div className="grid gap-2 rounded-sm bg-surface p-2 text-sm">
        <p>{title.why}</p>
        {prey === null ? null : <p>Hits {prey.user} the most.</p>}
        {flavour === null ? null : <p className="border-t pt-2 text-muted-foreground italic">{flavour}</p>}
      </div>
      <p className="justify-self-end rounded-md border border-brass bg-surface px-3 text-lg font-semibold tabular-nums">
        {attacks === undefined || life === undefined
          ? '–'
          : `${Math.round(perGame(attacks))}/${Math.round(perGame(life))}`}
      </p>
    </article>
  )
}

/** A: every player as a Magic card. */
function CardsLook({ circle }: { circle: Circle }) {
  const titles = titlesOf(circle.friends)
  return (
    <>
      <h1 className="font-display text-2xl font-semibold">Your circle</h1>
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {circle.friends.map((friend) => {
          const title = titles.get(friend.user)
          return title === undefined ? null : <MagicCard key={friend.user} friend={friend} title={title} />
        })}
      </div>
    </>
  )
}

/** B: two friends against each other, and who hits whom. */
function RivalsLook({ circle }: { circle: Circle }) {
  const you = circle.friends.find((friend) => friend.you)
  const rival = you === undefined ? null : toughest(you.stats)
  return (
    <>
      <h1 className="font-display text-2xl font-semibold">Rivals</h1>
      {rival === null || you === undefined ? null : (
        <section className="surface grid gap-4 p-4">
          <div className="flex items-center justify-around">
            {[you.user, rival.user].map((user) => (
              <div key={user} className="grid justify-items-center gap-1">
                <Face id={user} name={user} className="size-16 text-2xl" />
                <h2 className="font-display text-lg font-bold">{user}</h2>
              </div>
            ))}
          </div>
          <p className="text-center text-sm text-muted-foreground">{rival.games} games together</p>
          <table className="w-full">
            <tbody>
              <VersusRow label="Games won" left={rival.wins} right={rival.losses} />
              <VersusRow label="Damage to the other" left={rival.damage_to} right={rival.damage_from} />
              <VersusRow label="Took the other out" left={rival.knocked_out} right={rival.knocked_out_by} />
            </tbody>
          </table>
        </section>
      )}
      <section className="surface overflow-x-auto p-4">
        <table className="w-full text-sm">
          <caption className="pb-2 text-left font-semibold">Who hits whom, damage a game</caption>
          <thead>
            <tr>
              <td />
              {circle.friends.map(({ user }) => (
                <th key={user} scope="col" className="p-2 text-xs font-medium">
                  {user}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {circle.friends.map(({ user, stats }) => (
              <tr key={user}>
                <th scope="row" className="p-2 text-left font-medium">
                  {user}
                </th>
                {circle.friends.map((prey) => {
                  const met = stats.rivals.find((one) => one.user === prey.user)
                  const rate = met === undefined ? null : met.damage_to / met.games
                  return (
                    <td
                      key={prey.user}
                      className={cn(
                        'p-2 text-center tabular-nums',
                        rate !== null && rate >= 15 && 'bg-primary/30 font-bold',
                      )}
                    >
                      {rate === null ? '–' : rateText(rate)}
                    </td>
                  )
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </>
  )
}

/** C: the story of the circle: the last game, how each plays in a line, the records. */
function StoryLook({ circle }: { circle: Circle }) {
  const titles = titlesOf(circle.friends)
  const { last } = circle
  const nameAt = (seat: number): string | undefined => last?.seats.find((one) => one.seat === seat)?.name
  return (
    <>
      <h1 className="font-display text-2xl font-semibold">Your circle</h1>
      {last === null ? null : (
        <section className="surface grid gap-3 p-4">
          <p className="text-sm text-muted-foreground">Last game, yesterday</p>
          <h2 className="font-display text-2xl font-bold">
            {last.seats.find((seat) => seat.place === 1)?.name} won after {last.turns} turns
          </h2>
          <ul className="grid gap-2 sm:grid-cols-3">
            {awardsOf(last).map((award) => (
              <li key={award.id} className="rounded-lg border p-3 text-sm">
                <p className="font-semibold text-primary">{award.title}</p>
                <p>{nameAt(award.seat)}</p>
                <p className="text-muted-foreground">{award.text}</p>
              </li>
            ))}
          </ul>
        </section>
      )}
      <section className="grid gap-2">
        <h2 className="text-lg font-semibold">The players</h2>
        <ul className="surface divide-y">
          {circle.friends.map(({ user, stats }) => (
            <li key={user} className="flex items-center gap-3 p-3">
              <Face id={user} name={user} />
              <div className="min-w-0 text-sm">
                <p className="font-semibold">
                  {user}, {titles.get(user)?.title}
                </p>
                <p className="text-muted-foreground">{titles.get(user)?.why}</p>
              </div>
              <p className="ml-auto text-xs text-muted-foreground">Won {ofGames(stats.wins, stats.games)}</p>
            </li>
          ))}
        </ul>
      </section>
      <section className="grid gap-2">
        <h2 className="text-lg font-semibold">Records</h2>
        <ul className="grid gap-2 sm:grid-cols-2">
          {circle.records.filter(isKnownRecord).map((record) => (
            <li key={record.key} className="surface p-3 text-sm">
              <p className="text-muted-foreground">{RECORDS[record.key].title}</p>
              <p className="font-semibold">{recordText(record)}</p>
              <p>{friendOf(circle, record.holder)?.user ?? 'The whole table'}</p>
            </li>
          ))}
        </ul>
      </section>
    </>
  )
}

/** One of the three directions. */
export function Look({ look, api }: { look: 'a' | 'b' | 'c'; api: StatsApi }) {
  return (
    <StatsFrame api={api} width={look === 'a' ? 'wide' : 'page'}>
      {(circle) => {
        if (look === 'a') return <CardsLook circle={circle} />
        if (look === 'b') return <RivalsLook circle={circle} />
        return <StoryLook circle={circle} />
      }}
    </StatsFrame>
  )
}
