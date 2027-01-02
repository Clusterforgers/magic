// Goal: on a phone the players a spell may target stand among the answers where one press answers, the opponents before the viewer, for 2 to 6 seats; where several targets are chosen the bar holds no list, the board and the pods take the presses.
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { Answer, Target } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'

const PHONE = { width: 390, height: 844 }

/** A table that asks for `min` to `max` targets: every player where `faces`, and creatures of the next seat. */
async function targets(seats: number, faces: boolean, min: number, max: number, viewport = PHONE) {
  const game = fixtureGame({ seats, board: 'duel', prompt: 'targets-paid' })
  const { store } = game.session
  const answer = vi.fn((_answer: Answer) => true)
  const view = render(
    <GameContext value={{ ...game, session: { ...game.session, answer } }}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  const card = (id: number): HTMLElement =>
    must(view.container.querySelector<HTMLElement>(`[data-area="opponents"] button[data-object-id="${id}"]`))
  // The boards lay out a frame after they mount.
  await waitFor(() =>
    expect(view.container.querySelector('[data-area="opponents"] button[data-object-id]')).not.toBeNull(),
  )
  // Creatures the table draws, so the choice is made on the board.
  const creatures = [
    ...view.container.querySelectorAll<HTMLElement>('[data-area="opponents"] button[data-object-id]'),
  ]
    .map((button) => Number(button.dataset['objectId']))
    .filter((id) => store.getState().objectsById[id]?.types.includes('Creature') === true)
    .slice(0, 3)
  const legal: Target[] = [
    ...(faces ? Array.from({ length: seats }, (_, seat): Target => ({ Player: seat })) : []),
    ...creatures.map((id): Target => ({ Object: { id, counter: 0 } })),
  ]
  const pending = must(store.getState().pending)
  const { kind } = pending.decision
  if (typeof kind === 'string' || !('ChooseTargets' in kind))
    throw new Error('the targets-paid prompt chooses targets')
  act(() =>
    store.setState({
      pending: {
        ...pending,
        id: pending.id + 1,
        decision: {
          ...pending.decision,
          kind: { ChooseTargets: { ...kind.ChooseTargets, legal, min, max } },
        },
      },
    }),
  )
  return { answer, card, creatures, user: userEvent.setup(), ...view }
}
const bar = (): HTMLElement => must(document.querySelector<HTMLElement>('[data-slot="prompt-actions"]'))

describe('one target', () => {
  it.each([2, 3, 4, 6])(
    'offers every player among the answers at %i seats, and one press answers',
    async (seats) => {
      const { answer, user } = await targets(seats, true, 1, 1)
      const players = within(within(bar()).getByRole('group', { name: 'Players' })).getAllByRole('button')
      expect(players).toHaveLength(seats)
      expect(screen.getAllByRole('group', { name: 'Players' })).toHaveLength(1)
      expect(players.at(-1)).toHaveAccessibleName(/\(you\)/)
      await user.click(must(players[0]))
      expect(answer.mock.calls).toEqual([[{ ChooseTargets: { Targets: [{ Player: 1 }] } }]])
    },
  )

  it('adds no group of players where none may be a target', async () => {
    await targets(2, false, 1, 1)
    expect(screen.queryByRole('group', { name: 'Players' })).toBeNull()
  })
})

describe('several targets', () => {
  it('keeps the bar to its sentence and its answers', async () => {
    const { user, card, creatures } = await targets(2, true, 0, 2)
    await user.click(card(must(creatures[0])))
    expect(screen.queryByRole('group', { name: 'Players' })).toBeNull()
    expect(screen.queryByRole('list', { name: 'Your targets' })).toBeNull()
    expect(within(bar()).getByRole('button', { name: /^Confirm targets/ })).toBeEnabled()
  })
})
