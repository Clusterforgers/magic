/** Goal: `?prompt=targets-shares|mana-mix|each-card` hand the viewer, at every seat count, a decision the wire parser accepts whose cards are on the table, drawn by the prompt that asks it as one question, and one answer clears it. */
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { parseMessage } from '@/net/parse'
import { must } from '@/test-utils/batches'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'
import { fixtureGame } from './devGame'

describe.each([
  ['targets-shares', '[data-slot="card-choices"]', ['Give all 4', 'Confirm targets']],
  ['mana-mix', '[data-slot="mana-mix"]', ['All 5 green']],
  ['each-card', '[data-slot="each-card"]', ['Yes for all', /^Yes for all \d$/]],
])('?prompt=%s', (prompt, slot, presses) => {
  it.each([2, 4, 12])('is one question of real cards at %i seats', async (seats) => {
    const game = fixtureGame({ seats, prompt })
    const { pending, view } = game.session.store.getState()
    const { decision, id, asking } = must(pending)
    expect(parseMessage({ type: 'Decision', id, decision, ...(asking ? { asking } : {}) }).ok).toBe(true)
    const ids = new Set(must(view).objects.map((object) => object.id))
    for (const card of asking?.as_one?.cards ?? []) expect(ids.has(card)).toBe(true)
    render(
      <GameContext value={game}>
        <TableOptionsContext value={{}}>
          <GameTable />
        </TableOptionsContext>
      </GameContext>,
    )
    expect(document.querySelector(slot)).not.toBeNull()
    const user = userEvent.setup()
    const players = screen.queryByRole('group', { name: 'Players' })
    if (players !== null) await user.click(must(within(players).getAllByRole('button')[0]))
    for (const name of presses) await user.click(must(screen.getAllByRole('button', { name })[0]))
    expect(game.session.store.getState().pending).toBeNull()
  })
})
