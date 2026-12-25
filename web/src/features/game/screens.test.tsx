// Goal: the game page opens its socket before the code of its screens is in, says it is connecting until the screen's code came, and then draws the screen the game calls for with what the server had sent meanwhile.
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderGame } from '@/test-utils/gameHarness'
import { LOBBY } from './screens'

describe('the game page whose screens are still loading', () => {
  it('connects first, keeps saying so and draws the waiting room once its code is in', async () => {
    const game = await renderGame({ screensLate: true })
    expect(LOBBY.ready()).toBe(false)
    game.join(0, 2)
    expect(screen.getByRole('heading', { name: 'Connecting to the game…' })).toBeInTheDocument()
    expect(await screen.findByRole('button', { name: /ready/i })).toBeInTheDocument()
    expect(LOBBY.ready()).toBe(true)
    expect(screen.queryByRole('heading', { name: 'Connecting to the game…' })).toBeNull()
    game.unmount()
  })
})
