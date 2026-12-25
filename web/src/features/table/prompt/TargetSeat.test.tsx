// Goal: a player's button in a window that covers the pods says the life that a hit takes, which in Two-Headed Giant is the team's, and the team; a seat out of the game has no life to say.
import { render } from '@testing-library/react'
import { expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { must } from '@/test-utils/batches'
import { fixtureGame } from '../dev/devGame'
import { TargetSeat } from './TargetSeat'

function lifeOf(seat: number, options: Partial<Parameters<typeof fixtureGame>[0]> = {}) {
  const game = fixtureGame({ seats: 4, ...options })
  const view = render(
    <GameContext value={game}>
      <TargetSeat seat={seat} />
    </GameContext>,
  )
  const players = must(game.session.store.getState().view).players
  return {
    text: view.container.textContent,
    players,
    life: view.container.querySelector('[data-slot="target-life"]'),
  }
}

it.each([1, 2, 3])('says the life of seat %i at a table without teams', (seat) => {
  const { text, players } = lifeOf(seat)
  expect(text).toBe(`, life ${must(players[seat]).life}`)
})

it('says one life for both seats of a team in Two-Headed Giant, and the team', () => {
  const [bo, dee] = [lifeOf(1, { teams: 'two_headed_giant' }), lifeOf(3, { teams: 'two_headed_giant' })]
  expect(bo.life?.textContent).toBe(dee.life?.textContent)
  expect(bo.text).toMatch(/2/)
  expect(bo.text?.length).toBeGreaterThan(bo.life?.textContent?.length ?? 0)
})
