import { useEffect, useState } from 'react'
import { joinNames } from '@/features/games/format'
import { forgetSeat, keptSeats } from '@/lib/keptSeats'
import { ApiError } from '@/net/api'
import type { Api } from '@/net/api'

/** A game a guest of this browser has a seat in: where it stands and who else plays. */
export interface KeptGame {
  game: string
  status: 'lobby' | 'running'
  text: string
}

/** How many seats are asked after: an evening has one game at a time. */
const ASKED = 2

/**
 * The games this browser keeps a guest's seat of that still wait for them, asked once as the page opens. A game that is
 * over is left out and one that is gone is forgotten; a question that fails says nothing.
 */
export function useKeptGames(api: Pick<Api, 'getGame'>): readonly KeptGame[] {
  const [games, setGames] = useState<readonly KeptGame[]>([])
  useEffect(() => {
    let stale = false
    const asked = keptSeats()
      .slice(0, ASKED)
      .map(async (kept): Promise<KeptGame[]> => {
        try {
          const info = await api.getGame(kept.game)
          if (info.result !== null || info.delve !== undefined) return []
          const others = info.seats.filter((seat) => seat.seat !== kept.seat && seat.name !== '')
          const who = others.length === 0 ? '' : ` with ${joinNames(others.map((seat) => seat.name))}`
          return [
            {
              game: kept.game,
              status: info.started ? 'running' : 'lobby',
              text: `${info.started ? 'Continue your game' : 'Back to your lobby'}${who}`,
            },
          ]
        } catch (error) {
          if (error instanceof ApiError && error.code === 'not_found') forgetSeat(kept.game)
          return []
        }
      })
    if (asked.length > 0)
      void Promise.all(asked).then((found) => {
        if (!stale) setGames(found.flat())
      })
    return () => {
      stale = true
    }
  }, [api])
  return games
}
