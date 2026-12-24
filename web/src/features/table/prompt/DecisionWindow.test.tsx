// Goal: a list stands in a window over the table at every size: off a phone its foot holds the question and the answers, on a phone they stay in the bar, one set sent once; View table (V) puts the window away, the question standing in the dock meanwhile, and brings it back; Escape cancels where there is a Cancel and puts any other window away.
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { Answer } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'

/** The dev prompt `prompt` on a table of this size, every answer going to a spy. */
function table(prompt: string, viewport: { width: number; height: number }) {
  const game = fixtureGame({ seats: 2, board: 'duel', prompt })
  const answer = vi.fn((_answer: Answer) => true)
  const view = render(
    <GameContext value={{ ...game, session: { ...game.session, answer } }}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  return { ...view, answer, user: userEvent.setup() }
}

const RAIL = { width: 1100, height: 800 }
const PHONE = { width: 390, height: 844 }

const WIDE = { width: 1400, height: 900 }
const line = (): HTMLElement => must(document.querySelector<HTMLElement>('[data-slot="decision-line"]'))
const windowOf = (): HTMLElement => must(document.querySelector<HTMLElement>('[data-slot="decision-window"]'))

describe('the window of a list', () => {
  it.each([
    ['a wide window', WIDE, 'window'],
    ['a rail', RAIL, 'window'],
    ['a phone', PHONE, 'bar'],
  ] as const)('stands over the table on %s with one set of answers', (_name, viewport, home) => {
    table('costs', viewport)
    expect(windowOf().closest('[data-slot="choice-host"]')).not.toBeNull()
    expect(line()).toHaveAttribute('data-home', home)
    expect(windowOf().contains(line())).toBe(home === 'window')
    expect(document.querySelectorAll('[data-slot="prompt-actions"]')).toHaveLength(1)
    expect(line().querySelector('[data-slot="prompt-actions"] button')).not.toBeNull()
  })

  it('draws one Confirm, and sends it once however often it is pressed', async () => {
    const { answer, user } = table('costs', RAIL)
    await user.dblClick(screen.getByRole('button', { name: /^Confirm costs/ }))
    expect(answer).toHaveBeenCalledTimes(1)
  })

  it.each([
    ['a wide window', WIDE],
    ['a rail', RAIL],
  ])('is put away with V on %s, the question in the dock, and comes back', async (_name, viewport) => {
    const { user } = table('mode-two', viewport)
    expect(windowOf()).not.toHaveAttribute('data-peek')
    await user.keyboard('v')
    expect(windowOf()).toHaveAttribute('data-peek')
    expect(line()).toHaveAttribute('data-home', 'dock')
    await user.keyboard('v')
    expect(windowOf()).not.toHaveAttribute('data-peek')
    expect(line()).toHaveAttribute('data-home', 'window')
  })

  it.each([
    ['mode', WIDE],
    ['costs', RAIL],
    ['mode', PHONE],
  ] as const)('Escape cancels the cast from the window of %s', async (prompt, viewport) => {
    const { user, answer } = table(prompt, viewport)
    await user.keyboard('{Escape}')
    expect(answer.mock.calls).toEqual([['Undo']])
  })

  it('Escape puts a window with nothing to cancel away and answers nothing', async () => {
    const { user, answer } = table('scry', WIDE)
    await user.keyboard('{Escape}')
    expect(windowOf()).toHaveAttribute('data-peek')
    expect(answer).not.toHaveBeenCalled()
  })
})
