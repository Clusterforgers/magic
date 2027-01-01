import { useNavigate } from '@tanstack/react-router'
import { useCallback, useEffect, useState } from 'react'
import { useAuthStore } from '@/features/auth/context'
import { moveSeat } from '@/lib/keptSeats'
import { fragmentOf, seatLinkPath } from '@/lib/seatLink'
import { readyOnArrival } from '@/lib/startOnArrival'
import type { Api } from '@/net/api'
import { describeLobbyError } from '@/net/lobbyErrors'
import type { NextGame } from '@/protocol/generated'
import { forgetLastTable } from './lastTable'

/** The calls behind Play again. */
export type AgainApi = Pick<Api, 'nextGame' | 'playAgain'>

/** How often a page asks whether somebody opened the table again. */
export const AGAIN_POLL_MS = 3000

/** The finished game a page may play again: its id and the seat's token, none for a seat of the signed-in session. */
export interface Finished {
  game: string
  token: string | undefined
}

/** What a page knows of the next table, and the press that goes there. */
export interface NextTable {
  /** The table somebody opened; null while nobody did. */
  next: NextGame | null
  /** Which button waits for the server. */
  going: 'ready' | 'choose' | null
  /** Why the last press failed. */
  problem: string | null
  /** Opens the table or comes to the one that is open: ready at once, or with the deck still to choose. */
  go(ready: boolean): void
}

/**
 * Asks every few seconds, while the page is in view, whether the table of `finished` is open again, and brings the
 * player there on a press. Nobody goes there without one. `null` asks nothing.
 */
export function useNextTable(api: AgainApi, finished: Finished | null): NextTable {
  const navigate = useNavigate()
  const auth = useAuthStore()
  const [next, setNext] = useState<NextGame | null>(null)
  const [going, setGoing] = useState<NextTable['going']>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const game = finished?.game
  const token = finished?.token

  useEffect(() => {
    if (game === undefined) return
    let stale = false
    let asking = false
    const ask = (): void => {
      if (asking || document.visibilityState === 'hidden') return
      asking = true
      api
        .nextGame(game, { token })
        .then((found) => {
          if (!stale) setNext((before) => (JSON.stringify(before) === JSON.stringify(found) ? before : found))
        })
        // The line keeps what it said; the next look may work.
        .catch(() => undefined)
        .finally(() => {
          asking = false
        })
    }
    ask()
    const timer = window.setInterval(ask, AGAIN_POLL_MS)
    document.addEventListener('visibilitychange', ask)
    return () => {
      stale = true
      window.clearInterval(timer)
      document.removeEventListener('visibilitychange', ask)
    }
  }, [api, game, token])

  const go = useCallback(
    (ready: boolean): void => {
      if (game === undefined || going !== null) return
      setGoing(ready ? 'ready' : 'choose')
      setProblem(null)
      api
        .playAgain(game, { token })
        .then(async (table) => {
          if (ready) readyOnArrival(table.game)
          forgetLastTable()
          if (token !== undefined) moveSeat(game, { game: table.game, seat: table.seat, token })
          if (auth.getState().status === 'signed-in') void auth.getState().loadGames()
          await navigate({
            to: '/game/$gameId',
            params: { gameId: table.game },
            hash: token === undefined ? undefined : fragmentOf(seatLinkPath(table.game, table.seat, token)),
          })
        })
        .catch((error: unknown) => setProblem(describeLobbyError(error, 'again')))
        .finally(() => setGoing(null))
    },
    [api, auth, game, going, navigate, token],
  )
  return { next, going, problem, go }
}
