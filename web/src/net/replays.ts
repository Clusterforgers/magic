/**
 * `GET /api/games/{id}/replay?seat=N` of `mtg-server` (docs/server.md, Replays): a finished game step by step as seat N
 * saw it, its hand and every card it knew included; without a seat the asker's own, else the first. The session cookie
 * rides along; a guest is refused (401).
 */
import type { PlayerId, Replay, ReplayHead, ReplayReaction } from '@/protocol/generated'
import type { Fetch } from './api'
import { withWholeObjects } from './alike'
import { isCount, isInt, isListOf, isRecord, isText } from './check'

/** Why a replay did not load: none to show (an unknown game, one that has not ended), no session, the network, or anything else. */
export type ReplayFailure = 'not_found' | 'signed_out' | 'network' | 'failed'

/** A replay that did not load, with its reason. */
export class ReplayError extends Error {
  readonly reason: ReplayFailure

  constructor(reason: ReplayFailure) {
    super(reason)
    this.name = 'ReplayError'
    this.reason = reason
  }
}

/**
 * A page of the replay body, checked as far as the page relies on it: names, the seat it is seen from, where the page
 * starts in a replay of `total` steps, and steps of which the replay's first is at `from_seq` 0.
 */
export function readReplay(body: unknown): Replay | null {
  if (!isRecord(body) || !isListOf(body.names, isText) || !Array.isArray(body.steps)) return null
  if (typeof body.viewer !== 'number' || body.viewer < 0 || body.viewer > body.names.length) return null
  if (typeof body.total !== 'number' || typeof body.first !== 'number') return null
  if (body.steps.length === 0 || body.first + body.steps.length > body.total) return null
  const first: unknown = body.steps[0]
  if (body.first === 0 && (!isRecord(first) || first.from_seq !== 0)) return null
  if (
    !body.steps.every((step: unknown) => isRecord(step) && Array.isArray(step.events) && isRecord(step.table))
  )
    return null
  return { ...body, steps: body.steps.map(withWholeObjects) } as Replay
}

/**
 * Loads page `page` of the replay of `game` seen from `seat` (null: the asker's own seat, else the first; `table`: from
 * no seat, every hand face down, whose viewer is the number after the last seat); `fetch` defaults to the global one.
 */
export async function loadReplay(
  game: string,
  seat: PlayerId | 'table' | null,
  fetch?: Fetch,
  signal?: AbortSignal,
  page = 0,
): Promise<Replay> {
  const send: Fetch = fetch ?? ((url, request) => globalThis.fetch(url, request))
  let response: Response
  let text: string
  const query = [seat === null ? null : `seat=${seat}`, page === 0 ? null : `page=${page}`]
    .filter((part) => part !== null)
    .join('&')
  try {
    response = await send(`/api/games/${encodeURIComponent(game)}/replay${query === '' ? '' : `?${query}`}`, {
      credentials: 'include',
      signal,
    })
    text = await response.text()
  } catch {
    throw new ReplayError('network')
  }
  if (response.status === 404) throw new ReplayError('not_found')
  if (response.status === 401) throw new ReplayError('signed_out')
  let body: unknown = null
  try {
    body = JSON.parse(text)
  } catch {
    body = null
  }
  const replay = response.ok ? readReplay(body) : null
  if (replay === null) throw new ReplayError('failed')
  return replay
}

const isTurn = (value: unknown): value is ReplayHead['turns'][number] =>
  isRecord(value) && isCount(value.turn) && isCount(value.seat) && isCount(value.step)

const isLife = (value: unknown): value is ReplayHead['life'][number][number] =>
  isRecord(value) && isCount(value.step) && isInt(value.life)

/** Whether `value` is a moment as far as its sentence and its place rely on it. */
export const isMoment = (value: unknown): value is ReplayHead['moments'][number] =>
  isRecord(value) &&
  isText(value.kind) &&
  isCount(value.from) &&
  isCount(value.to) &&
  isCount(value.seat) &&
  (value.against === null || isCount(value.against)) &&
  (value.amount === null || isCount(value.amount)) &&
  (value.card === null || isText(value.card)) &&
  isCount(value.weight)

const isReaction = (value: unknown): value is ReplayReaction =>
  isRecord(value) &&
  isCount(value.step) &&
  isText(value.emoji) &&
  isRecord(value.by) &&
  isText(value.by.name) &&
  (value.about === undefined || isCount(value.about))

/** The head of a replay, checked as far as the time line relies on it. */
export function readReplayHead(body: unknown): ReplayHead | null {
  if (!isRecord(body) || !isListOf(body.names, isText) || !isCount(body.total)) return null
  if (!isListOf(body.turns, isTurn) || !isListOf(body.moments, isMoment) || !isText(body.source)) return null
  if (!isListOf(body.life, (line): line is ReplayHead['life'][number] => isListOf(line, isLife))) return null
  return {
    ...(body as ReplayHead),
    reactions: isListOf(body.reactions, isReaction) ? body.reactions : [],
    cut_short: isText(body.cut_short) ? body.cut_short : null,
  }
}

/**
 * What the replay of `game` holds (`GET /api/games/{id}/replay/head`): its turns, lives and moments. A server that knows
 * no heads, a game without one and a body the page cannot read are all null: the replay plays without it.
 */
export async function loadReplayHead(
  game: string,
  fetch?: Fetch,
  signal?: AbortSignal,
): Promise<ReplayHead | null> {
  const send: Fetch = fetch ?? ((url, request) => globalThis.fetch(url, request))
  try {
    const response = await send(`/api/games/${encodeURIComponent(game)}/replay/head`, {
      credentials: 'include',
      signal,
    })
    return response.ok ? readReplayHead(await response.json()) : null
  } catch {
    return null
  }
}
