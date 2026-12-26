/**
 * The made-up circle of the wire fixture as a stats client: the pages under `/dev/stats` and their tests read it in
 * place of a server. `state` picks what the account has behind it.
 */
import { StatsError } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import fixture from '@/protocol/fixtures/stats.json'
import type {
  BestMoment,
  BetweenSide,
  GameStats,
  PlayerStats,
  ReplayMoment,
  StatsBetween,
  StatsCircle,
  StatsGames,
  StatsSharing,
} from '@/protocol/generated'

interface Fixture {
  circle: StatsCircle
  players: Record<string, PlayerStats>
  empty: PlayerStats
  between: Record<string, StatsBetween>
  game: GameStats
  sharing: StatsSharing
}

/** The answers of the server for the circle of Ada, who asks. */
export const WIRE = fixture as unknown as Fixture

/** The account that looks at the pages. */
export const VIEWER = 'ada'

/** The clock of the made-up circle: the evening after its last game. */
export const FIXTURE_NOW = Date.parse('2026-10-15T19:00:00Z')

/** What an account can have behind it; `error` and `loading` are calls that fail or never answer. */
export type StatsState = 'full' | 'none' | 'bots' | 'few' | 'error' | 'loading'

const gone = (): Promise<never> => Promise.reject(new StatsError('The server answered with HTTP 404.', 404))

/** A pair the fixture does not list, put together from what each of the two holds about the other. */
function betweenOf(user: string, other: string): StatsBetween | undefined {
  const listed = WIRE.between[`${user}/${other}`]
  if (listed !== undefined) return listed
  const mirrored = WIRE.between[`${other}/${user}`]
  if (mirrored !== undefined)
    return { ...mirrored, sides: mirrored.sides.toReversed() as StatsBetween['sides'], recent: [] }
  const rival = WIRE.players[user]?.rivals.find((one) => one.user === other)
  if (rival === undefined) return undefined
  const side = (
    name: string,
    wins: number,
    damage: number,
    knock_outs: number,
    attacks: number,
  ): BetweenSide => {
    return {
      user: name,
      wins,
      damage,
      knock_outs,
      attacks,
      attacks_all: attacks * 2,
      attacks_even: attacks,
      removal: Math.round(damage / 20),
    }
  }
  return {
    version: 1,
    games: rival.games,
    allied: 0,
    neither: rival.games - rival.wins - rival.losses,
    sides: [
      side(user, rival.wins, rival.damage_to, rival.knocked_out, rival.attacks_to),
      side(other, rival.losses, rival.damage_from, rival.knocked_out_by, rival.attacks_from),
    ],
    recent: [],
  }
}

/** Moments of games the fixture tells of: who, against whom, how much, by which card. */
const TOLD: readonly Pick<ReplayMoment, 'kind' | 'against' | 'amount' | 'card' | 'on'>[] = [
  { kind: 'BigHit', against: 1, amount: 31, card: 'Craterhoof Behemoth', on: null },
  { kind: 'Comeback', against: null, amount: 3, card: null, on: null },
  { kind: 'BoardWipe', against: null, amount: 14, card: 'Blasphemous Act', on: null },
  { kind: 'End', against: null, amount: 22, card: 'Ghalta, Primal Hunger', on: null },
  { kind: 'BigDraw', against: null, amount: 9, card: 'Shamanic Revelation', on: null },
  { kind: 'Knockout', against: 2, amount: 12, card: 'Atraxa, Praetors’ Voice', on: null },
]

/** The best moments of `user`, who sat first in games they finished with others of the circle. */
function momentsOf(user: string, stats: PlayerStats): BestMoment[] {
  const others = WIRE.circle.players.map((one) => one.user).filter((one) => one !== user)
  return stats.recent.slice(0, TOLD.length).flatMap((game, at) => {
    const told = TOLD[at]
    if (told === undefined) return []
    const names = [user, ...others.slice(0, at === 2 ? 1 : 3)]
    const moment: ReplayMoment = { ...told, seat: 0, from: 40 + at, to: 42 + at, weight: 90 - at }
    return [{ game: game.game, date: game.date, names, moment }]
  })
}

/** One player as they were after a few games: no style yet, and the numbers of a newcomer. */
function young(user: string, stats: PlayerStats): PlayerStats {
  const falk = WIRE.players.falk ?? stats
  return {
    ...falk,
    user,
    decks: stats.decks.slice(0, 1).map((deck) => ({ ...deck, games: falk.games })),
    recent: stats.recent.slice(0, falk.games),
    records: [],
    rivals: stats.rivals
      .filter((rival) => rival.user === 'bela' || rival.user === VIEWER)
      .map((rival) => ({ ...rival, games: 2, wins: 1, losses: 1, damage_to: 21, damage_from: 17 })),
  }
}

/** The answers in one state. */
export function fixtureApi(state: StatsState = 'full'): StatsApi {
  const ada = WIRE.players[VIEWER] ?? WIRE.empty
  const alone: StatsCircle = { ...WIRE.circle, players: WIRE.circle.players.slice(0, 1), records: [] }
  const nothing: PlayerStats = {
    ...WIRE.empty,
    user: VIEWER,
    kind: 'people',
    waiting: 0,
    games_by_kind: state === 'bots' ? { bots: 23 } : {},
  }
  const player = (user: string, kind: StatsGames): PlayerStats | undefined => {
    const stats = WIRE.players[user]
    if (stats === undefined) return undefined
    // The fixture counts games between people alone; the other kinds answer with the same numbers under their own name.
    if (kind !== 'people') {
      const games = stats.games_by_kind[kind] ?? 0
      if (games === 0) return { ...WIRE.empty, user, kind, games_by_kind: stats.games_by_kind }
      return { ...stats, kind, games, wins: Math.floor(games / 2), rivals: [], records: [] }
    }
    if (state === 'none' || state === 'bots') return user === VIEWER ? nothing : undefined
    return state === 'few' ? young(user, stats) : stats
  }
  const calls: StatsApi = {
    circle: () =>
      Promise.resolve(
        state === 'none' || state === 'bots'
          ? alone
          : state === 'few'
            ? {
                ...WIRE.circle,
                players: WIRE.circle.players.slice(0, 2),
                records: WIRE.circle.records.slice(0, 1),
              }
            : WIRE.circle,
      ),
    everybody: async () => {
      const circle = await calls.circle()
      const players = circle.players.flatMap((one) => player(one.user, 'people') ?? [])
      return { circle, players }
    },
    player: (user, kind = 'people') => {
      const stats = player(user, kind)
      return stats === undefined ? gone() : Promise.resolve(stats)
    },
    moments: (user, kind = 'people') => {
      const stats = player(user, kind)
      return stats === undefined ? gone() : Promise.resolve({ moments: momentsOf(user, stats) })
    },
    between: (user, other) => {
      const both = betweenOf(user, other)
      return both === undefined ? gone() : Promise.resolve(both)
    },
    game: (id) => Promise.resolve({ ...WIRE.game, game: id, date: ada.recent[0]?.date ?? WIRE.game.date }),
    sharing: () => Promise.resolve(WIRE.sharing),
    share: (show) => Promise.resolve({ show }),
  }
  if (state !== 'error' && state !== 'loading') return calls
  const circle = (): Promise<never> =>
    state === 'loading'
      ? new Promise(() => undefined)
      : Promise.reject(new StatsError('Could not reach the server.', 0))
  return { ...calls, circle, everybody: circle }
}
