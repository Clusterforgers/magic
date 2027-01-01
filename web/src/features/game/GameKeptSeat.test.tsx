/** Goal: a guest's seat is kept in the browser once the server let them in, not before and not for a signed-in player, and is forgotten when the host closes the game or gives the seat away, while a lost connection keeps it. */
import { afterEach, describe, expect, it } from 'vitest'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { keptSeats } from '@/lib/keptSeats'
import { jsonResponse } from '@/test-utils/fakeFetch'
import { renderGame } from '@/test-utils/gameHarness'

afterEach(() => localStorage.clear())

const script = {
  game: () =>
    jsonResponse(200, { started: true, seats: [{ seat: 1, name: 'Cy' }], connected: [], result: null }),
}
const link = { seat: 1, token: 'tok' }
const kept = () => keptSeats().map(({ seat, token }) => ({ seat, token }))

describe('the seat of a guest', () => {
  it('is kept once the server answered', async () => {
    const h = await renderGame({ link, script })
    expect(kept()).toEqual([])
    h.join(1)
    expect(kept()).toEqual([link])
    h.fail()
    expect(kept()).toEqual([link])
  })

  it('is not kept for a signed-in player', async () => {
    const user = { id: 'u', username: 'Ada_L', is_admin: false }
    const auth = createAuthStore({
      api: { ...offlineAccounts, me: async () => user, myGames: async () => [] },
      initial: { status: 'signed-in', user },
    })
    const h = await renderGame({ link, script, auth })
    h.join(1)
    expect(kept()).toEqual([])
  })

  it.each([
    ['the host closed the game', 4002],
    ['the host gave it away', 4001],
    ['the table was ended', 4003],
  ])('is forgotten when %s', async (_what, code) => {
    const h = await renderGame({ link, script })
    h.join(1)
    expect(kept()).toEqual([link])
    h.close(code)
    await h.settle()
    expect(kept()).toEqual([])
  })
})
