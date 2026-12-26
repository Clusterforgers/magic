/**
 * `GET` and `POST /api/games/{id}/play-on` of `mtg-server` (docs/replays.md, Play on): from which steps of a replay its
 * player may play the game on, and the game that does. The session cookie rides along.
 */
import type { NextGame, PlayOnOffer, PlayOnRequest } from '@/protocol/generated'
import type { Fetch } from './api'
import { isCount, isFlag, isListOf, isRecord, isText } from './check'
import { readNextGame } from './parseLobbies'

const LEVELS: readonly PlayOnOffer['level'][] = ['easy', 'normal', 'hard', 'very_hard']

const isSeat = (value: unknown): value is PlayOnOffer['seats'][number] =>
  isRecord(value) && isCount(value.seat) && isText(value.name) && isFlag(value.bot) && isCount(value.until)

/** The offer, checked. */
export function readPlayOnOffer(body: unknown): PlayOnOffer | null {
  if (!isRecord(body) || !isCount(body.seat) || !isCount(body.until) || !isText(body.why)) return null
  const level = LEVELS.find((one) => one === body.level)
  if (level === undefined || !isListOf(body.seats, isSeat)) return null
  return { seat: body.seat, until: body.until, why: body.why, level, seats: body.seats }
}

/** Why a call failed, in a sentence for the player. */
export class PlayOnError extends Error {}

const BROKEN = 'Something went wrong on the server. Try again later.'

async function ask<T>(
  game: string,
  read: (body: unknown) => T | null,
  init: RequestInit,
  fetch?: Fetch,
): Promise<T> {
  const send: Fetch = fetch ?? ((url, request) => globalThis.fetch(url, request))
  let response: Response
  let body: unknown = null
  try {
    response = await send(`/api/games/${encodeURIComponent(game)}/play-on`, {
      credentials: 'include',
      ...init,
    })
  } catch {
    throw new PlayOnError('Could not reach the server. Check your connection and try again.')
  }
  try {
    body = await response.json()
  } catch {
    body = null
  }
  if (!response.ok) {
    // The server's own sentence says why not from this step, how long to wait, or that it runs too many games.
    const told = isRecord(body) && isText(body.message) && response.status < 500 ? body.message : BROKEN
    throw new PlayOnError(response.status === 404 ? 'Only its players can play this game on.' : told)
  }
  const value = read(body)
  if (value === null) throw new PlayOnError(BROKEN)
  return value
}

/** From where the signed-in player may play `game` on; the first question about a game may take some seconds. */
export const loadPlayOnOffer = (game: string, fetch?: Fetch, signal?: AbortSignal): Promise<PlayOnOffer> =>
  ask(game, readPlayOnOffer, { signal }, fetch)

/** Opens the game that goes on after a step of the replay of `game`. */
export const playOn = (game: string, asked: PlayOnRequest, fetch?: Fetch): Promise<NextGame> =>
  ask(
    game,
    readNextGame,
    {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(asked),
    },
    fetch,
  )
