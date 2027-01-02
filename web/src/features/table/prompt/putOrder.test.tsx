/** Goal: cards of the hand put on top of the library in any order are one question: each card pressed says when it is drawn, and the question of the order that follows is answered with the presses and never drawn; an order of other cards, of another source or asked a second time is drawn as ever. */
import { act, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Answer, DecisionKind, ObjectId, ServerMessage } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf } from '@/test-utils/combatTable'
import { startSession } from '@/test-utils/harness'
import { renderLiveTable } from '@/test-utils/tableHarness'
import { fixtureLookup } from '../dev/devGame'
import { buildFixture } from '../dev/fixture'
import { drawnWords, keepOrder, putsInOrder, takeOrder } from './putOrder'

const fixture = buildFixture({ seats: 2 })
const hand = must(fixture.view.players[0]?.hand.cards)
const [source] = creaturesOf(fixture, 1) as [ObjectId]
const PUT_BACK = 'Put two cards from your hand on top of your library in any order.'
const [first, second, third] = hand as [ObjectId, ObjectId, ObjectId]

function mount() {
  const h = startSession()
  h.join(0, 2)
  act(() => h.deliver({ type: 'Snapshot', seq: 1, state: fixture.view }))
  const table = renderLiveTable(h.session, fixtureLookup(fixture))
  const ask = (id: number, kind: DecisionKind): void =>
    act(() => h.deliver({ type: 'Decision', id, decision: { player: 0, kind } } satisfies ServerMessage))
  const orders = (): unknown[] =>
    (h.sentOf('Answer') as { answer: Answer }[]).flatMap(({ answer }) =>
      typeof answer === 'object' && 'OrderCards' in answer ? [answer.OrderCards] : [],
    )
  return { ...table, ask, orders }
}

const choice: DecisionKind = { ChooseCards: { source, from: [...hand], min: 2, max: 2, text: PUT_BACK } }
const order = (cards: ObjectId[]): DecisionKind => ({
  OrderCards: { source, cards, text: 'Put the cards on top of your library in any order.' },
})

describe('cards put back in an order', () => {
  it.each([
    ['as pressed', [first, second], true],
    ['as pressed the other way round', [second, first], true],
    ['drawn where other cards are asked', [third, first], false],
  ])('are %s', async (_words, pressed, same) => {
    const { ask, orders, user, container } = mount()
    ask(51, choice)
    for (const id of pressed)
      await user.click(must(container.querySelector<HTMLElement>(`button[data-object-id="${id}"]`)))
    expect(container.textContent).toContain('Drawn first')
    await user.click(screen.getByRole('button', { name: 'Confirm: Put 2 on top' }))
    ask(52, order([first, second]))
    expect(orders()).toEqual(same ? [pressed] : [])
    expect(screen.queryByRole('button', { name: /^Confirm order/ }) === null).toBe(same)
  })
})

describe('the order kept', () => {
  it('is given once, to the same cards of the same source', () => {
    const session = {}
    expect(takeOrder(session, 1, [3, 4])).toBeNull()
    keepOrder(session, 1, [4, 3])
    expect(takeOrder(session, 1, [3, 4])).toEqual([4, 3])
    expect(takeOrder(session, 1, [3, 4])).toBeNull()
    keepOrder(session, 1, [4, 3])
    expect(takeOrder(session, 2, [3, 4])).toBeNull()
    keepOrder(session, 1, [4, 3])
    expect(takeOrder(session, 1, [3, 4, 5])).toBeNull()
  })

  it.each([
    [PUT_BACK, 2, true],
    [PUT_BACK, 1, false],
    ['Put the cards on the bottom of your library in any order.', 3, false],
    ['Discard 2 cards.', 2, false],
  ])('"%s" with up to %i asks for it: %s', (text, most, asks) => {
    expect(putsInOrder(text, most)).toBe(asks)
  })

  it('says when each card is drawn', () => {
    expect([0, 1, 2].map(drawnWords)).toEqual(['Drawn first', 'Drawn 2nd', 'Drawn 3rd'])
  })
})
