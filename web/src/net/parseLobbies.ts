/**
 * The answers of the game browser endpoints and of the game lookup, checked down to their leaves. Each reader returns
 * `null` for a body that does not have the documented shape, so a caller never holds a half-typed value; unknown extra
 * fields are dropped.
 */
import type {
  CardIdentity,
  GameInfo,
  GameOrigin,
  HostInvite,
  HostInvites,
  GameSeat,
  Joined,
  LobbyCommander,
  LobbyGame,
  NextGame,
  NextGameBody,
  TeamsBody,
  Visibility,
} from '@/protocol/generated'
import { isCount, isFlag, isListOf, isRecord, isText } from './check'
import { isTeams, readHouseRules } from './houseRules'
import { isGameResult, readSeatDeck } from './seatFacts'

const VISIBILITIES: Record<Visibility, true> = { public: true, invite: true }

/** True for the two visibilities a game has. */
export const isVisibility = (value: unknown): value is Visibility =>
  isText(value) && Object.hasOwn(VISIBILITIES, value)

// `YYYY-MM-DDTHH:MM:SSZ`, the layout the server writes; the page puts it in a `datetime` attribute.
const STAMP = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/

/** A card's identity, `undefined` when left out, or `null` when it is not one. */
function readIdentity(value: unknown): CardIdentity | undefined | null {
  if (value === undefined) return undefined
  if (!isRecord(value) || !isText(value.oracle_id)) return null
  const printing = value.printing_id
  if (printing === undefined) return { oracle_id: value.oracle_id }
  return isText(printing) ? { oracle_id: value.oracle_id, printing_id: printing } : null
}

/** One commander of a row, or `null` when it is unreadable. */
function readLobbyCommander(item: unknown): LobbyCommander | null {
  if (!isRecord(item) || !isCount(item.seat) || !isText(item.name)) return null
  const identity = readIdentity(item.identity)
  if (identity === null) return null
  return { seat: item.seat, name: item.name, ...(identity === undefined ? {} : { identity }) }
}

/** A row's commanders: an empty list when left out, `null` when any is unreadable. */
function readLobbyCommanders(value: unknown): LobbyCommander[] | null {
  if (value === undefined) return []
  if (!Array.isArray(value)) return null
  const commanders = value.map(readLobbyCommander)
  return commanders.every((commander) => commander !== null) ? commanders : null
}

/** One row of the listing, or `null` when a field is missing, mistyped or impossible (more seats filled than exist). */
export function readLobbyGame(item: unknown): LobbyGame | null {
  if (!isRecord(item)) return null
  const {
    game,
    host,
    format,
    manual_play: manual,
    filled,
    total,
    created_at: createdAt,
    age_secs: age,
  } = item
  if (!isText(game) || !isText(host) || !isText(format) || !isFlag(manual)) return null
  if (!isCount(filled) || !isCount(total) || !isCount(age) || filled > total) return null
  if (!isText(createdAt) || !STAMP.test(createdAt)) return null
  const rules = readHouseRules(item.house_rules)
  if (rules === null) return null
  const running = item.running === undefined ? false : item.running
  if (!isFlag(running)) return null
  const seated = item.seated === undefined ? false : item.seated
  if (!isFlag(seated)) return null
  const commanders = readLobbyCommanders(item.commanders)
  if (commanders === null) return null
  return {
    game,
    host,
    format,
    ...(rules === undefined ? {} : { house_rules: rules }),
    manual_play: manual,
    filled,
    total,
    created_at: createdAt,
    age_secs: age,
    ...(running ? { running } : {}),
    ...(commanders.length > 0 ? { commanders } : {}),
    ...(seated ? { seated } : {}),
  }
}

/** The rows of `GET /api/lobbies`, or `null` when the body or any row is unreadable. */
export function readLobbyList(body: unknown): LobbyGame[] | null {
  if (!isRecord(body) || !isListOf(body.games, isRecord)) return null
  const games: LobbyGame[] = []
  for (const item of body.games) {
    const game = readLobbyGame(item)
    if (game === null) return null
    games.push(game)
  }
  return games
}

/**
 * The seat a join gave and the game it is in (the only place a join by code learns the id). `token` is `null` when the
 * account already held the seat, and must be there either way.
 */
export function readJoined(body: unknown): Joined | null {
  if (!isRecord(body) || !isText(body.game) || body.game === '' || !isCount(body.seat)) return null
  const { token } = body
  if (token !== null && !isText(token)) return null
  return { game: body.game, seat: body.seat, token }
}

/** What `PUT /api/games/{id}/seats/{n}/deck` answers: the facts the table now knows of the seat's deck. */
export { readSeatDeck }

/** The visibility `PATCH /api/games/{id}` answers with. */
export function readVisibility(body: unknown): Visibility | null {
  return isRecord(body) && isVisibility(body.visibility) ? body.visibility : null
}

const isHostInvite = (item: unknown): item is HostInvite =>
  isRecord(item) && isCount(item.seat) && isText(item.name) && isText(item.token) && item.token !== ''

/** What `GET /api/games/{id}/invites` tells the host. */
export function readHostInvites(body: unknown): HostInvites | null {
  if (!isRecord(body) || !isListOf(body.seats, isHostInvite)) return null
  const { code } = body
  if (code !== null && (!isText(code) || code === '')) return null
  return { code, seats: body.seats.map(({ seat, name, token }) => ({ seat, name, token })) }
}

/** The table `POST /api/games/{id}/again` answers with. */
export function readNextGame(body: unknown): NextGame | null {
  if (!isRecord(body) || !isText(body.game) || body.game === '' || !isCount(body.seat)) return null
  if (!isListOf(body.here, isText) || !isFlag(body.started)) return null
  return { game: body.game, seat: body.seat, here: body.here, started: body.started }
}

/** What `GET /api/games/{id}/next` answers: the table that follows, or null while there is none. */
export function readNextGameBody(body: unknown): NextGameBody | null {
  if (!isRecord(body)) return null
  if (body.next === null) return { next: null, ...(isText(body.watch) ? { watch: body.watch } : {}) }
  const next = readNextGame(body.next)
  return next === null ? null : { next }
}

/** The teams `PUT /api/games/{id}/teams` answers with: the ones now in force, or null for none. */
export function readTeamsBody(body: unknown): TeamsBody | null {
  if (!isRecord(body)) return null
  if (body.teams === null) return { teams: null }
  return isTeams(body.teams) ? { teams: body.teams } : null
}

/** Whether it says from which replay a game was played on. */
export const isGameOrigin = (value: unknown): value is GameOrigin =>
  isRecord(value) && isText(value.game) && isCount(value.step) && isCount(value.turn)

function readGameSeat(item: unknown): GameSeat | null {
  return isRecord(item) && isCount(item.seat) && isText(item.name)
    ? { seat: item.seat, name: item.name }
    : null
}

/**
 * The answer of `GET /api/games/{id}`. A server from before the lobby showed readiness sends no `ready` (nobody is
 * known to be ready then) and one from before visibility sends no `visibility` (it listed nothing, so its games were
 * invite-only), one from before Commander sends no `format` (it played Normal only) and one from before manual cards
 * sends no `manual_play` (no table played by hand); a field that is there must be right. `house_rules` is there only for
 * a game with rules set.
 */
export function readGameInfo(body: unknown): GameInfo | null {
  if (!isRecord(body) || !isFlag(body.started) || !Array.isArray(body.seats)) return null
  const format = body.format === undefined ? 'normal' : body.format
  if (!isText(format) || format === '') return null
  if (!isListOf(body.connected, isCount)) return null
  const ready = body.ready === undefined ? [] : body.ready
  if (!isListOf(ready, isCount)) return null
  const visibility = body.visibility === undefined ? 'invite' : body.visibility
  if (!isVisibility(visibility)) return null
  const manual = body.manual_play === undefined ? false : body.manual_play
  if (!isFlag(manual)) return null
  const rules = readHouseRules(body.house_rules)
  if (rules === null) return null
  const result = body.result === null || isGameResult(body.result) ? body.result : undefined
  if (result === undefined) return null
  if (body.delve !== undefined && !isText(body.delve)) return null
  if (body.tournament_match !== undefined && !isFlag(body.tournament_match)) return null
  if (body.host !== undefined && !isCount(body.host)) return null
  const seats: GameSeat[] = []
  for (const item of body.seats) {
    const seat = readGameSeat(item)
    if (seat === null) return null
    seats.push(seat)
  }
  return {
    format,
    started: body.started,
    seats,
    connected: body.connected,
    ready,
    result,
    visibility,
    manual_play: manual,
    ...(rules === undefined ? {} : { house_rules: rules }),
    ...(isText(body.delve) ? { delve: body.delve } : {}),
    ...(body.tournament_match === true ? { tournament_match: true } : {}),
    ...(isCount(body.host) ? { host: body.host } : {}),
    ...(isGameOrigin(body.from) ? { from: body.from } : {}),
  }
}
