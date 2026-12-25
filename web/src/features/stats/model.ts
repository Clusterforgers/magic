/** What the stats page reads: the viewer's circle with everybody's numbers, and small questions about them. */
import { StatsError } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import type {
  GameStats,
  PlayerStats,
  StatFigure,
  StatKey,
  StatsDeck,
  StatsPlayer,
  StatsRecord,
  StatsRival,
} from '@/protocol/generated'

/** Players of the circle whose numbers are read; the ones the viewer plays with most come first. */
export const MAX_FRIENDS = 12

/** One player with their numbers. */
export interface Friend {
  user: string
  /** The viewer. */
  you: boolean
  /** Games between people only. */
  stats: PlayerStats
}

/** The viewer and the people they finished a game with. */
export interface Circle {
  friends: readonly Friend[]
  /** The players past `MAX_FRIENDS`, by name alone. */
  more: readonly StatsPlayer[]
  records: readonly StatsRecord[]
  /** The viewer's last game between people. */
  last: GameStats | null
}

/** A failed call that only leaves something out; an answer that never arrived fails the page. */
const orNull = <T>(call: Promise<T>): Promise<T | null> =>
  call.catch((error: unknown) => {
    if (error instanceof StatsError && error.status === 404) return null
    throw error
  })

/** Reads the circle: who is in it, then everybody's numbers and the last game at once. */
export async function loadCircle(api: Pick<StatsApi, 'circle' | 'player' | 'game'>): Promise<Circle> {
  const { players, records } = await api.circle()
  const shown = players.slice(0, MAX_FRIENDS)
  // A friend who hides their stats between the two calls is left out like one who hid them before.
  const all = await Promise.all(shown.map((player) => orNull(api.player(player.user))))
  const friends = all.flatMap((stats, index) =>
    stats === null ? [] : [{ user: stats.user, you: index === 0, stats }],
  )
  const latest = friends[0]?.you === true ? friends[0].stats.recent[0] : undefined
  const last = latest === undefined ? null : await orNull(api.game(latest.game))
  return { friends, more: players.slice(MAX_FRIENDS), records, last }
}

/** The friend called `user`. */
export const friendOf = (circle: Circle, user: string): Friend | undefined =>
  circle.friends.find((friend) => friend.user === user)

/** One counted thing of a player. */
export const figureOf = (stats: PlayerStats, key: StatKey): StatFigure | undefined =>
  stats.figures.find((figure) => figure.key === key)

/** What a figure comes to in a game. */
export const perGame = (figure: StatFigure): number => (figure.games === 0 ? 0 : figure.total / figure.games)

/** The deck a player brings most. */
export const mainDeck = (stats: PlayerStats): StatsDeck | undefined => stats.decks[0]

/** The commanders of a deck, or its name; null where the viewer may know neither. */
export const deckName = (deck: StatsDeck): string | null =>
  deck.commanders.length > 0 ? deck.commanders.map((card) => card.name).join(' and ') : (deck.name ?? null)

/** Games two players need together before a sentence compares them. */
export const PAIR_FROM = 3

/** The rival with the highest `score` a game, among those with enough games; null when all are zero. */
export function topRival(stats: PlayerStats, score: (rival: StatsRival) => number): StatsRival | null {
  const best = stats.rivals
    .filter((rival) => rival.games >= PAIR_FROM)
    .toSorted((a, b) => score(b) / b.games - score(a) / a.games)[0]
  return best === undefined || score(best) === 0 ? null : best
}

/** Whom a player hits hardest. */
export const target = (stats: PlayerStats): StatsRival | null => topRival(stats, (rival) => rival.damage_to)

/** Who hits a player hardest. */
export const hunter = (stats: PlayerStats): StatsRival | null => topRival(stats, (rival) => rival.damage_from)

/** Who wins the largest share of the games they share. */
export const toughest = (stats: PlayerStats): StatsRival | null => topRival(stats, (rival) => rival.losses)

/** The wins a player who wins their share of each table would have. */
export const evenShare = (stats: PlayerStats): number =>
  // In a game of teams a place is the team's, so the places are the teams at the table.
  stats.tables.reduce((sum, table) => sum + table.games / Math.max(1, table.places.length), 0)
