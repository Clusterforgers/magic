import { anchor } from '@/features/learn/anchors'
import { cn } from '@/lib/utils'
import { PAIR_FROM, target } from './model'
import type { Circle } from './model'
import { rateText } from './words'

/** Most players the table holds; the ones the viewer plays with most come first. */
export const TABLE_PLAYERS = 7

/**
 * Who hits whom: a row for each player who hits, a column for each who is hit, damage a game in between. The one a
 * player hits hardest is on gold and bold; the sentence above says how to read the table.
 */
export function AttackTable({ circle }: { circle: Circle }) {
  const people = circle.friends
    .filter(({ stats }) => stats.rivals.some((rival) => rival.games >= PAIR_FROM))
    .slice(0, TABLE_PLAYERS)
  if (people.length < 3) return null
  const names = new Set(people.map((friend) => friend.user))
  const hardest = people
    .flatMap(({ user, stats }) => {
      const prey = target(stats)
      return prey === null ? [] : [{ user, prey, rate: prey.damage_to / prey.games }]
    })
    .toSorted((a, b) => b.rate - a.rate)[0]
  return (
    <section aria-labelledby="hits-title" {...anchor('stats.table')} className="grid gap-3">
      <div className="grid gap-1">
        <h2 id="hits-title" className="text-lg font-semibold">
          Who hits whom
        </h2>
        {hardest === undefined ? null : (
          <p className="text-sm text-muted-foreground">
            {hardest.user} hits {hardest.prey.user} the hardest of all: {rateText(hardest.rate)} damage a
            game.
          </p>
        )}
      </div>
      <div
        className="surface relative overflow-x-auto"
        tabIndex={0}
        role="region"
        aria-labelledby="hits-title"
      >
        <table className="w-full text-sm">
          <caption className="sr-only">Damage a game: each row is who hits, each column who is hit</caption>
          <thead>
            <tr className="border-b text-xs text-muted-foreground">
              <th scope="col" className="px-3 py-2 text-left font-medium">
                Who hits
              </th>
              {people.map(({ user }) => (
                <th key={user} scope="col" className="px-1 py-2 text-center font-medium">
                  <span className="sr-only">hits </span>
                  <span className="inline-block max-w-14 truncate align-bottom sm:max-w-20" title={user}>
                    {user}
                  </span>
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y">
            {people.map(({ user, stats }) => {
              const prey = target(stats)?.user
              const top = prey !== undefined && names.has(prey) ? prey : null
              return (
                <tr key={user}>
                  <th scope="row" className="max-w-28 truncate px-3 py-2 text-left font-medium" title={user}>
                    {user}
                  </th>
                  {people.map((other) => {
                    const rival = stats.rivals.find((one) => one.user === other.user)
                    return (
                      <td
                        key={other.user}
                        data-top={other.user === top || undefined}
                        className={cn(
                          'px-1 py-2 text-center tabular-nums',
                          other.user === top ? 'bg-primary/15 font-bold' : 'text-muted-foreground',
                        )}
                      >
                        {rival === undefined ? '–' : rateText(rival.damage_to / Math.max(1, rival.games))}
                        {other.user === top ? <span className="sr-only"> (the hardest)</span> : null}
                      </td>
                    )
                  })}
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
      <p className="text-xs text-muted-foreground">
        Damage in a game both play. Bold on gold: the one that player hits the hardest. A dash: no game
        together.
      </p>
    </section>
  )
}
