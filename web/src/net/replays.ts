/**
 * `GET /api/games/{id}/replay?seat=N` of `mtg-server` (docs/server.md, Replays): a finished game step by step as seat N
 * saw it, its hand and every card it knew included; without a seat the asker's own, else the first. The session cookie
 * rides along; a guest is refused (401).
 */
import type { PlayerId, Replay } from '@/protocol/generated'
import type { Fetch } from './api'
import { isListOf, isRecord, isText } from './check'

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
  if (typeof body.viewer !== 'number' || body.viewer < 0 || body.viewer >= body.names.length) return null
  if (typeof body.total !== 'number' || typeof body.first !== 'number') return null
  if (body.steps.length === 0 || body.first + body.steps.length > body.total) return null
  const first: unknown = body.steps[0]
  if (body.first === 0 && (!isRecord(first) || first.from_seq !== 0)) return null
  if (
    !body.steps.every((step: unknown) => isRecord(step) && Array.isArray(step.events) && isRecord(step.table))
  )
    return null
  return body as Replay
}

/**
 * Loads page `page` of the replay of `game` seen from `seat` (null: the asker's own seat, else the first); `fetch`
 * defaults to the global one.
 */
export async function loadReplay(
  game: string,
  seat: PlayerId | null,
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
