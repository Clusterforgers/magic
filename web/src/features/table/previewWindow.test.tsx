// Goal: a card read from a window a question lays its cards out in opens the narrow panel, which leaves the question in sight, while a card of the table opens the wide one; no card is chosen by reading it.
import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { must } from '@/test-utils/batches'
import { GameTable } from './GameTable'
import { fixtureGame } from './dev/devGame'
import { TableOptionsContext } from './tableOptions'

const original = { width: window.innerWidth, height: window.innerHeight }

function resize(width: number, height: number): void {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height })
}

beforeEach(() => resize(1440, 900))
afterEach(() => resize(original.width, original.height))

it.each([
  ['the opening hand', 'mulligan', '[data-opening-card]', false],
  ['a search', 'cards-many', '[data-candidate]', false],
  ['the board', 'targets', '[data-battlefield-seat="1"] [data-object-id]', true],
])('a card of %s', (_name, prompt, selector, wide) => {
  const game = fixtureGame({ seats: 2, prompt })
  render(
    <GameContext value={game}>
      <TableOptionsContext value={{}}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  const card = must(document.querySelector<HTMLElement>(selector))
  card.getBoundingClientRect = () => new DOMRect(500, 300, 90, 126)
  fireEvent.pointerEnter(card, { pointerType: 'mouse' })
  fireEvent.mouseEnter(card)
  fireEvent.mouseOver(card)
  fireEvent.keyDown(document.body, { key: 'r' })
  const panel = screen.getByTestId('card-preview')
  expect(panel).toHaveAttribute('data-pinned', 'true')
  expect(panel.dataset.layout === 'wide').toBe(wide)
  expect(document.querySelector('[data-highlight="selected"]')).toBeNull()
  expect(game.session.store.getState().pending).not.toBeNull()
})
