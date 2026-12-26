import { useNavigate } from '@tanstack/react-router'
import { useCallback } from 'react'
import { useAuthStore } from '@/features/auth/context'
import { fragmentOf, seatLinkPath } from '@/lib/seatLink'
import { makeQuickGame } from './makeQuickGame'
import type { QuickPlayApis } from './makeQuickGame'

/** Makes a quick game and goes to its page; the promise ends once that page stands, and fails when no game was made. */
export function useStartGame({ games, precons }: Pick<QuickPlayApis, 'games' | 'precons'>) {
  const navigate = useNavigate()
  const auth = useAuthStore()
  return useCallback(
    async (setup: Parameters<typeof makeQuickGame>[0]): Promise<void> => {
      const seat = await makeQuickGame(setup, { games, precons })
      if (auth.getState().status === 'signed-in') void auth.getState().loadGames()
      await navigate({
        to: '/game/$gameId',
        params: { gameId: seat.game },
        hash: fragmentOf(seatLinkPath(seat.game, 0, seat.token)),
      })
    },
    [auth, games, navigate, precons],
  )
}
