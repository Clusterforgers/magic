/**
 * `/dev/stats`: the stats pages over a made-up circle, with no server. `look=a|b|c` shows the three directions they were
 * chosen from, `page=player|versus` a player and two against each other (`who`, `other`), `games=bots|delves` another
 * kind of games, `state=…` the circle's states, and `page=end` the awards of the end screen.
 */
import { getRouteApi } from '@tanstack/react-router'
import { useMemo } from 'react'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { CirclePage } from '../CirclePage'
import { PlayerPage } from '../PlayerPage'
import { VersusPage } from '../VersusPage'
import { FIXTURE_NOW, fixtureApi, VIEWER } from './fixture'
import type { StatsState } from './fixture'
import { Look } from './looks'

const route = getRouteApi('/dev/stats')

const clock = (): number => FIXTURE_NOW
const STATES: readonly StatsState[] = ['full', 'none', 'bots', 'few', 'error', 'loading']

export function DevStatsRoute() {
  const { look, page, who = VIEWER, other = 'bela', games, state: asked } = route.useSearch()
  const state = STATES.find((one) => one === asked) ?? 'full'
  // An account of its own for each state, since the pages keep what they read under the account.
  const signedIn = useMemo(
    () =>
      createAuthStore({
        api: offlineAccounts,
        initial: { status: 'signed-in', user: { id: `dev-${state}`, username: VIEWER, is_admin: false } },
      }),
    [state],
  )
  const api = useMemo(() => fixtureApi(state), [state])
  return (
    <AuthContext.Provider value={signedIn}>
      {look !== undefined ? (
        <Look look={look === 'b' || look === 'c' ? look : 'a'} api={api} />
      ) : page === 'player' ? (
        <PlayerPage
          key={who}
          user={who}
          kind={games === 'bots' || games === 'delves' ? games : 'people'}
          api={api}
          clock={clock}
        />
      ) : page === 'versus' ? (
        <VersusPage user={who} other={other} api={api} clock={clock} />
      ) : (
        <CirclePage api={api} clock={clock} />
      )}
    </AuthContext.Provider>
  )
}
