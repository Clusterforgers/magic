// Goal: nothing shown for a moment lies over an open choice window: a reveal waits while a window with a question is open and stands again when it closes, a reveal of the cards the window offers ends with it, and Escape in the window leaves what waits alone.
import { act, fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { must } from '@/test-utils/batches'
import type { ObjectView } from '@/protocol/generated'
import { fixtureGame } from '../dev/devGame'
import { MomentsContext, createMoments } from './store'
import type { RevealMoment } from './moments'
import { TableMoments } from './TableMoments'

const TABLES: Array<[string, number]> = [
  ['two seats', 2],
  ['four seats', 4],
]

function mount(seats: number, cards: 'offered' | 'others') {
  const game = fixtureGame({ seats, prompt: 'cards-many' })
  const state = game.session.store.getState()
  const kind = must(state.pending).decision.kind
  if (typeof kind !== 'object' || !('ChooseCards' in kind)) throw new Error('no card choice')
  const { from } = kind.ChooseCards
  const shown = Object.values(state.objectsById).filter(
    (object): object is ObjectView => object != null && from.includes(object.id) === (cards === 'offered'),
  )
  const moment: RevealMoment = {
    kind: 'reveal',
    key: 'one',
    player: 1,
    cards: shown.slice(0, 2),
    why: null,
  }
  const moments = createMoments()
  const at = (waiting: boolean) => (
    <GameContext value={game}>
      <MomentsContext value={moments}>
        <TableMoments waiting={waiting} />
      </MomentsContext>
    </GameContext>
  )
  const view = render(at(false))
  act(() => moments.show([moment]))
  const reveal = (): HTMLElement | null => screen.queryByRole('region', { name: /reveals$/ })
  return { reveal, moments, window: (open: boolean) => view.rerender(at(open)) }
}

describe.each(TABLES)('a reveal with %s', (_name, seats) => {
  it('waits under an open window and stands again after it', () => {
    const { reveal, window } = mount(seats, 'others')
    expect(reveal()).not.toBeNull()
    window(true)
    expect(reveal()).toBeNull()
    fireEvent.keyDown(document, { key: 'Escape' })
    window(false)
    expect(reveal()).not.toBeNull()
  })

  it('of the cards the window offers ends with the window', () => {
    const { reveal, moments, window } = mount(seats, 'offered')
    expect(reveal()).not.toBeNull()
    window(true)
    window(false)
    expect(reveal()).toBeNull()
    expect(moments.store.getState().items).toHaveLength(0)
  })
})
