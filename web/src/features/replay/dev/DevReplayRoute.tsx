import { useSearch } from '@tanstack/react-router'
import { useMemo } from 'react'
import type { Fetch } from '@/net/api'
import type { Replay } from '@/protocol/generated'
import { jsonResponse } from '@/test-utils/fakeFetch'
import { ReplayPage } from '../ReplayPage'
import { cutShort, loadFilm } from './films'
import type { Film } from './films'
import { commanderReplay, duelReplay, REPLAY_FIXTURE_MARKER } from './fixture'
import type { DevGame, DevView } from './replaySearch'

/** The id the dev replay is loaded under. */
const DEV_REPLAY_GAME = '00000000-0000-4000-8000-00000000dev1'

/** `replay` as the server answers a request for `url`: seen from the seat it names, else the first. */
function seenFrom(replay: Replay, url: string): Replay {
  const seat = new URL(url, 'http://dev.invalid').searchParams.get('seat')
  return seat === null ? replay : { ...replay, viewer: Number(seat) }
}

const films = new Map<DevGame, Promise<{ replay: Replay; head: Film['head'] | null }>>()

/** The replay of `game` and its head, null where the server knows none. */
function filmOf(game: DevGame): Promise<{ replay: Replay; head: Film['head'] | null }> {
  const make = async (): Promise<{ replay: Replay; head: Film['head'] | null }> => {
    if (game === 'duel') return { replay: duelReplay(), head: null }
    if (game === 'commander') return { replay: commanderReplay(), head: null }
    const film = await loadFilm(game === 'short' ? 'short' : 'long')
    if (game === 'cut') return cutShort(film)
    if (game === 'old') return { ...film, head: null }
    return game === 'rebuilt' ? { ...film, head: { ...film.head, source: 'Rebuilt' } } : film
  }
  const made = films.get(game) ?? make()
  films.set(game, made)
  return made
}

/** The `fetch` the replay page is given for a view: it answers the replay request without a server. */
function devReplayFetch(view: DevView, game: DevGame): Fetch {
  return async (url) => {
    switch (view) {
      case 'loading':
        return new Promise<never>(() => undefined)
      case 'missing':
        return jsonResponse(404, { error: 'not_found', message: 'no replay' })
      case 'signed-out':
        return jsonResponse(401, { error: 'unauthenticated', message: 'Sign in first.' })
      case 'offline':
        throw new TypeError('Failed to fetch')
      case 'broken':
        return jsonResponse(200, { steps: 'none' })
      case 'game': {
        const { replay, head } = await filmOf(game)
        if (!url.endsWith('/replay/head')) return jsonResponse(200, seenFrom(replay, url))
        return head === null ? jsonResponse(404, { error: 'not_found' }) : jsonResponse(200, head)
      }
    }
  }
}

/**
 * `/dev/replay?game=long`: the real replay page over a replay in memory. `game` is one of `DEV_GAMES`; `step` opens it at a step (`last` for the end); `view` is `game`,
 * `loading`, `missing`, `signed-out`, `offline` or `broken`.
 */
export function DevReplayRoute() {
  const { view, game, step, seat, play, moment, by } = useSearch({ from: '/dev/replay' })
  const fetch = useMemo(() => devReplayFetch(view, game), [view, game])
  return (
    <>
      <p className="sr-only" data-fixture={REPLAY_FIXTURE_MARKER}>
        Development replay
      </p>
      <ReplayPage
        key={`${view}-${game}-${step}`}
        game={DEV_REPLAY_GAME}
        fetch={fetch}
        start={step === 'last' ? Number.MAX_SAFE_INTEGER : step}
        place={{ seat, play, moment, by }}
      />
    </>
  )
}
