// Goal: the awards at the end of a game wait for the server to count it (a few tries, only while it does not know the game), name the players as the table did, say so in words when there are none or they do not come, and the switch in the settings shows the stored choice, stores a new one and says when it could not.
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { listCache } from '@/net/listCache'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { StatsError } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import { WIRE } from './dev/fixture'
import { EndAwards } from './EndAwards'
import { StatsSharing } from './StatsSharing'

afterEach(() => {
  cleanup()
  listCache.clear()
})

function show(ui: React.ReactNode) {
  const store = createAuthStore({
    api: offlineAccounts,
    initial: { status: 'signed-in', user: { id: 'ada', username: 'ada', is_admin: false } },
  })
  render(<AuthContext.Provider value={store}>{ui}</AuthContext.Provider>)
}
const names = (seat: number): string => ['Ana', 'Bo', 'Cy', 'Dee'][seat] ?? ''
const unknown = () => Promise.reject(new StatsError('gone', 404))

describe('the awards of the game that just ended', () => {
  it('come once the server has counted it', async () => {
    const game = vi.fn<StatsApi['game']>().mockImplementationOnce(unknown).mockImplementationOnce(unknown)
    game.mockResolvedValue(WIRE.game)
    show(<EndAwards game="g" nameOf={names} api={{ game }} tries={[1, 1, 1]} />)
    expect(screen.getByRole('status')).toHaveTextContent('Counting the awards…')
    expect(await screen.findByRole('list', { name: 'Awards of this game' })).toBeVisible()
    expect(screen.getAllByRole('listitem')).toHaveLength(3)
    expect(screen.getByText(/^Most attacks: (Ana|Bo|Cy|Dee)$/)).toBeInTheDocument()
    expect(game).toHaveBeenCalledTimes(3)
  })

  it.each([
    ['a game that is still being counted says where they will be', 404, 'not_counted', 3, /not counted yet/],
    ['a game that stays unknown', 404, 'not_found', 3, /could not be read/],
    ['a failure that waiting does not mend', 500, null, 1, /could not be read/],
  ])('%s', async (_, status, code, asked, text) => {
    const game = vi.fn(() => Promise.reject(new StatsError('no', status, code)))
    show(<EndAwards game="g" nameOf={names} api={{ game }} tries={[1, 1]} />)
    expect(await screen.findByText(text)).toBeVisible()
    expect(game).toHaveBeenCalledTimes(asked)
  })

  it('a guest asks with the token of the seat and is sent to no page of an account', async () => {
    const game = vi.fn(() => Promise.reject(new StatsError('no', 404, 'not_counted')))
    show(<EndAwards game="g" nameOf={names} token="seat" api={{ game }} tries={[]} />)
    expect(await screen.findByText('The awards of this game are not counted yet.')).toBeVisible()
    expect(game).toHaveBeenCalledExactlyOnceWith('g', 'seat')
  })

  it('a quiet game says that nobody stood out', async () => {
    const quiet = {
      ...WIRE.game,
      seats: WIRE.game.seats.map((seat) => ({ ...seat, values: {}, against: [] })),
    }
    show(<EndAwards game="g" nameOf={names} api={{ game: () => Promise.resolve(quiet) }} />)
    expect(await screen.findByText('No awards this time: nobody stood out.')).toBeVisible()
  })
})

describe('the switch in the settings', () => {
  const toggle = () => screen.findByRole('switch', { name: /Show my stats to people I have played with/ })

  it.each([true, false])('shows the stored choice %s and stores the other', async (stored) => {
    const share = vi.fn((next: boolean) => Promise.resolve({ show: next }))
    show(<StatsSharing api={{ sharing: () => Promise.resolve({ show: stored }), share }} />)
    await waitFor(async () => expect(await toggle()).not.toHaveAttribute('aria-disabled', 'true'))
    expect(await toggle()).toHaveAttribute('aria-checked', String(stored))
    fireEvent.click(await toggle())
    await waitFor(async () => expect(await toggle()).toHaveAttribute('aria-checked', String(!stored)))
    expect(share).toHaveBeenCalledExactlyOnceWith(!stored)
  })

  it('goes back and says so when the choice could not be stored', async () => {
    const share = () => Promise.reject(new StatsError('Could not reach the server.', 0))
    show(<StatsSharing api={{ sharing: () => Promise.resolve({ show: true }), share }} />)
    await waitFor(async () => expect(await toggle()).not.toHaveAttribute('aria-disabled', 'true'))
    fireEvent.click(await toggle())
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not save this choice.')
    expect(await toggle()).toHaveAttribute('aria-checked', 'true')
  })
})
