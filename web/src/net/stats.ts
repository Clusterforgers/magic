/**
 * The statistics endpoints of `mtg-server` (docs/player-stats.md, Facts): the accounts the signed-in one may see, one of
 * them, two of them, one finished game, and whether others see the asker's own. The bodies are the generated types of
 * `mtg_protocol::rest`; every answer is checked at runtime and every failure is a `StatsError`. Every request carries
 * the session cookie.
 */
import type {
  BestMoments,
  CircleStats,
  GameStats,
  PlayerStats,
  StatsBetween,
  StatsCircle,
  StatsGames,
  StatsSharing,
} from '@/protocol/generated'
import type { Fetch } from './api'
import { isMoment } from './replays'
import { isCount, isFlag, isInt, isListOf, isRecord, isText } from './check'

/** A statistics call that did not work; `status` is 0 when no answer arrived, `code` is the server's word for it. */
export class StatsError extends Error {
  readonly status: number
  readonly code: string | null

  constructor(message: string, status: number, code: string | null = null) {
    super(message)
    this.name = 'StatsError'
    this.status = status
    this.code = code
  }
}

/** Options for `createStatsApi`. */
export interface StatsOptions {
  /** Defaults to the global `fetch`, looked up at call time. */
  fetch?: Fetch
  /** Prefix for every path; empty means the page origin. */
  baseUrl?: string
}

/** The statistics calls; each rejects with a `StatsError`. */
export interface StatsApi {
  /** `GET /api/stats/players`: the asker first, then the accounts it finished a game with. */
  circle(): Promise<StatsCircle>
  /** `GET /api/stats/circle`: the circle and everybody's numbers in games between people. */
  everybody(): Promise<CircleStats>
  /** `GET /api/stats/players/{user}`: one account in games of one kind. */
  player(user: string, kind?: StatsGames): Promise<PlayerStats>
  /** `GET /api/stats/players/{user}/moments`: the best moments of one account in games of one kind. */
  moments(user: string, kind?: StatsGames): Promise<BestMoments>
  /** `GET /api/stats/between/{user}/{other}`: two accounts in the games they shared. */
  between(user: string, other: string): Promise<StatsBetween>
  /** `GET /api/stats/games/{id}`: one finished game the asker sat in; `token` is the seat of one without an account. */
  game(id: string, token?: string): Promise<GameStats>
  /** `GET /api/stats/sharing`. */
  sharing(): Promise<StatsSharing>
  /** `PUT /api/stats/sharing`; resolves with the choice as stored. */
  share(show: boolean): Promise<StatsSharing>
}

const isNumber = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value)
const isCard = (value: unknown): boolean =>
  isRecord(value) && isText(value.name) && (value.oracle_id === undefined || isText(value.oracle_id))
const isListLike = (value: unknown, item: (one: Record<string, unknown>) => boolean): boolean =>
  Array.isArray(value) && value.every((one) => isRecord(one) && item(one))

const isRecordRow = (row: Record<string, unknown>): boolean =>
  isText(row.key) &&
  isInt(row.value) &&
  isText(row.holder) &&
  isText(row.game) &&
  isText(row.date) &&
  (row.card === undefined || isCard(row.card))

const isGameRow = (row: Record<string, unknown>): boolean =>
  isText(row.game) &&
  isText(row.date) &&
  isCount(row.turns) &&
  isCount(row.seats) &&
  isCount(row.place) &&
  isFlag(row.won) &&
  isListLike(row.commanders, isCard)

const isAxis = (row: Record<string, unknown>): boolean =>
  isText(row.key) && isInt(row.value) && isCount(row.sure) && isCount(row.games)

const isCircle = (body: unknown): body is StatsCircle =>
  isRecord(body) &&
  isFlag(body.sharing) &&
  isListLike(body.players, (row) => isText(row.user) && isCount(row.games) && isCount(row.together)) &&
  isListLike(body.records, isRecordRow)

const isPlayer = (body: unknown): body is PlayerStats =>
  isRecord(body) &&
  isText(body.user) &&
  isText(body.kind) &&
  isCount(body.games) &&
  isCount(body.wins) &&
  isRecord(body.games_by_kind) &&
  Object.values(body.games_by_kind).every(isCount) &&
  isCount(body.waiting) &&
  isListLike(
    body.tables,
    (row) => isCount(row.seats) && isCount(row.games) && isListOf(row.places, isCount),
  ) &&
  isListLike(
    body.figures,
    (row) =>
      isText(row.key) &&
      isCount(row.games) &&
      isInt(row.total) &&
      isInt(row.best) &&
      isText(row.best_game) &&
      (row.others === undefined || isNumber(row.others)),
  ) &&
  isRecord(body.style) &&
  isCount(body.style.needed) &&
  isListLike(body.style.axes, isAxis) &&
  isListLike(
    body.decks,
    (row) =>
      isListLike(row.commanders, isCard) &&
      isListOf(row.colors, isText) &&
      isCount(row.games) &&
      (row.name === undefined || isText(row.name)),
  ) &&
  isListLike(body.records, isRecordRow) &&
  isListLike(
    body.rivals,
    (row) =>
      isText(row.user) &&
      [row.games, row.wins, row.losses, row.damage_to, row.damage_from].every(isCount) &&
      [row.knocked_out, row.knocked_out_by].every(isCount),
  ) &&
  isListLike(body.recent, isGameRow)

const isEverybody = (body: unknown): body is CircleStats =>
  isRecord(body) && isCircle(body.circle) && isListLike(body.players, isPlayer)

const isBest = (body: unknown): body is BestMoments =>
  isRecord(body) &&
  isListLike(
    body.moments,
    (row) => isText(row.game) && isText(row.date) && isListOf(row.names, isText) && isMoment(row.moment),
  )

const isBetween = (body: unknown): body is StatsBetween =>
  isRecord(body) &&
  isCount(body.games) &&
  isCount(body.allied) &&
  isCount(body.neither) &&
  Array.isArray(body.sides) &&
  body.sides.length === 2 &&
  isListLike(
    body.sides,
    (side) =>
      isText(side.user) &&
      [side.wins, side.damage, side.knock_outs, side.attacks, side.attacks_all, side.removal].every(
        isCount,
      ) &&
      isNumber(side.attacks_even),
  ) &&
  isListLike(body.recent, isGameRow)

const isGame = (body: unknown): body is GameStats =>
  isRecord(body) &&
  isText(body.game) &&
  isText(body.date) &&
  isCount(body.turns) &&
  isListLike(
    body.seats,
    (seat) =>
      isCount(seat.seat) &&
      isText(seat.name) &&
      (seat.user === undefined || isText(seat.user)) &&
      isFlag(seat.bot) &&
      isCount(seat.place) &&
      isRecord(seat.values) &&
      Object.values(seat.values).every(isInt) &&
      isListLike(seat.against, (row) => isCount(row.seat) && isCount(row.damage) && isCount(row.attacks)),
  )

const isSharing = (body: unknown): body is StatsSharing => isRecord(body) && isFlag(body.show)

/** Builds the client; call it once, or use the shared `statsApi`. */
export function createStatsApi(options: StatsOptions = {}): StatsApi {
  const base = `${options.baseUrl ?? ''}/api/stats`

  async function call<T>(path: string, is: (body: unknown) => body is T, init: RequestInit = {}): Promise<T> {
    const send: Fetch = options.fetch ?? ((target, request) => globalThis.fetch(target, request))
    let response: Response
    let body: unknown
    try {
      response = await send(`${base}${path}`, { credentials: 'include', ...init })
      body = await response.json().catch(() => undefined)
    } catch {
      throw new StatsError('Could not reach the server.', 0)
    }
    if (!response.ok) {
      const code = isRecord(body) && isText(body.error) ? body.error : null
      throw new StatsError(`The server answered with HTTP ${response.status}.`, response.status, code)
    }
    if (!is(body)) throw new StatsError('The server sent an answer this page cannot read.', response.status)
    return body
  }
  const enc = encodeURIComponent

  return {
    circle: () => call('/players', isCircle),
    everybody: () => call('/circle', isEverybody),
    player: (user, kind = 'people') => call(`/players/${enc(user)}?games=${kind}`, isPlayer),
    moments: (user, kind = 'people') => call(`/players/${enc(user)}/moments?games=${kind}`, isBest),
    between: (user, other) => call(`/between/${enc(user)}/${enc(other)}`, isBetween),
    game: (id, token) =>
      call(
        `/games/${enc(id)}`,
        isGame,
        token === undefined ? {} : { headers: { Authorization: `Bearer ${token}` } },
      ),
    sharing: () => call('/sharing', isSharing),
    share: (show) =>
      call('/sharing', isSharing, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ show }),
      }),
  }
}

/** The client for the page origin, using the global `fetch`. */
export const statsApi: StatsApi = createStatsApi()

/** What a failed call says. */
export const describeStatsError = (error: unknown): string =>
  error instanceof StatsError ? error.message : 'Something went wrong. Try again.'
