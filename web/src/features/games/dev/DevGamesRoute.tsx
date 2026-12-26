import { useSearch } from '@tanstack/react-router'
import { useMemo } from 'react'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { MyGamesPage } from '../MyGamesPage'
import { FIXTURE_GAMES, GAMES_FIXTURE_MARKER, GAMES_NOW, manyGames } from './fixture'

const never = new Promise<never>(() => undefined)

/**
 * `/dev/games?view=list`: the real My games page signed in as Ada over games in memory. `view` is `list` (one game of
 * every kind), `many` (three hundred), `empty`, `loading` or `error`.
 */
export function DevGamesRoute() {
  const { view } = useSearch({ from: '/dev/games' })
  const auth = useMemo(
    () =>
      createAuthStore({
        api: {
          ...offlineAccounts,
          myGames: async () => {
            if (view === 'loading') return never
            if (view === 'error') throw new TypeError('Failed to fetch')
            return view === 'empty' ? [] : view === 'many' ? manyGames(300) : [...FIXTURE_GAMES]
          },
        },
        initial: { status: 'signed-in', user: { id: 'dev-ada', username: 'Ada_L', is_admin: false } },
      }),
    [view],
  )
  return (
    <AuthContext value={auth}>
      <p className="sr-only" data-fixture={GAMES_FIXTURE_MARKER}>
        Development list of my games
      </p>
      <MyGamesPage key={view} clock={() => GAMES_NOW} />
    </AuthContext>
  )
}
