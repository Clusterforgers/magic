/** Goal: on a phone, which shows one board at a time, every defender of an attack is one press away in the bar for 3 to 6 seats, exactly one is chosen, a press on another aims the attack there, and with one defender there is nothing to choose. */
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { Answer } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'

async function attack(seats: number) {
  const game = fixtureGame({ seats, board: 'duel', prompt: 'attack' })
  const { store } = game.session
  const answer = vi.fn((_answer: Answer) => true)
  render(
    <GameContext value={{ ...game, session: { ...game.session, answer } }}>
      <TableOptionsContext value={{ viewport: { width: 390, height: 844 } }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Choose all attackers' })).toBeInTheDocument(),
  )
  const pending = must(store.getState().pending)
  const { kind } = pending.decision
  if (typeof kind === 'string' || !('DeclareAttackers' in kind))
    throw new Error('the prompt declares attackers')
  const defenders = Array.from({ length: seats - 1 }, (_, at) => ({ Player: at + 1 }))
  const attackers = kind.DeclareAttackers.attackers.map((one) => ({ ...one, defenders }))
  act(() =>
    store.setState({
      pending: {
        ...pending,
        id: pending.id + 1,
        decision: { ...pending.decision, kind: { DeclareAttackers: { attackers } } },
      },
    }),
  )
  return { answer, attackers, user: userEvent.setup() }
}

describe('whom to attack', () => {
  it.each([3, 4, 6])('is one press for each defender at %i seats', async (seats) => {
    const { answer, attackers, user } = await attack(seats)
    const choices = () => within(screen.getByRole('radiogroup', { name: 'Attack at' })).getAllByRole('radio')
    expect(choices()).toHaveLength(seats - 1)
    const chosen = () => choices().map((one) => one.getAttribute('aria-checked') === 'true')
    expect(chosen().filter(Boolean)).toHaveLength(1)
    await user.click(must(choices().at(-1)))
    expect(chosen().at(-1)).toBe(true)
    expect(chosen().filter(Boolean)).toHaveLength(1)
    await user.click(screen.getByRole('button', { name: 'Choose all attackers' }))
    // The buttons take no press for a moment after the attack fills.
    await waitFor(async () => {
      await user.click(screen.getByRole('button', { name: 'Confirm attack' }))
      expect(answer).toHaveBeenCalled()
    })
    expect(answer.mock.calls[0]).toEqual([
      { DeclareAttackers: attackers.map(({ object }) => [object, { Player: seats - 1 }]) },
    ])
  })

  it('is no question with one defender', async () => {
    await attack(2)
    expect(screen.queryByRole('radiogroup', { name: 'Attack at' })).toBeNull()
  })
})
