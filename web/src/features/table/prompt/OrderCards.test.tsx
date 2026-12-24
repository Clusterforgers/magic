/** Goal: for 0 to 6 cards the order prompt lists every card in the order offered with Confirm open; a press or the card's number gives it the next place and a second press takes it back; Confirm sends the placed cards in the order pressed and the rest as they lie, every card once; the moves of a placed card, dragging, the names of equal cards and the words for either end of the library hold. */
import { fireEvent, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ObjectId } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'

const fixture = fixtureOf(2)
const hand = must(fixture.view.players[0]?.hand.cards)
const source = must(creaturesOf(fixture, 1)[0])
const sourceName = must(fixture.view.objects.find((o) => o.id === source)).name
const nameOf = (id: ObjectId): string => must(fixture.view.objects.find((o) => o.id === id)).name
const TOP = 'Put the cards on top of your library in any order.'
const BOTTOM = 'Put the cards on the bottom of your library in any order.'

function mount(cards: ObjectId[], text?: string) {
  const table = renderDecision({ OrderCards: { source, cards, ...(text === undefined ? {} : { text }) } })
  const tray = (name: 'placed' | 'rest'): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`[data-slot="order-${name}"]`))
  const shown = (name: 'placed' | 'rest'): ObjectId[] =>
    [...tray(name).querySelectorAll('li[data-card]')].map((row) => Number(row.getAttribute('data-card')))
  const card = (id: ObjectId): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`button[data-candidate="${id}"]`))
  const move = (id: ObjectId, way: 'up' | 'down'): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`button[data-card="${id}"][data-move="${way}"]`))
  const confirm = (): HTMLElement => screen.getByRole('button', { name: /^Confirm/ })
  return { ...table, tray, shown, card, move, confirm }
}
const [a, b, c, d] = hand.slice(0, 4) as [ObjectId, ObjectId, ObjectId, ObjectId]

describe('the cards at first', () => {
  it.each([0, 1, 2, 3, 4, 6])('%i of them lie in the order offered, and Confirm keeps it', async (count) => {
    const cards = hand.slice(0, count)
    const { shown, confirm, answer, user, marks } = mount(cards, TOP)
    expect(shown('placed')).toEqual([])
    expect(shown('rest')).toEqual(cards)
    expect(marks().size).toBe(0)
    expect(confirm()).toHaveTextContent('Keep this order')
    await user.dblClick(confirm())
    expect(answer.mock.calls).toEqual([[{ OrderCards: cards }]])
  })

  it.each([
    [TOP, `${sourceName}: ${TOP}`],
    [undefined, `${sourceName}: Put the 3 cards in order.`],
  ])('with the words %j reads "%s"', (words, sentence) => {
    expect(mount(hand.slice(0, 3), words).text()).toMatch(sentence)
  })
})

describe('placing cards', () => {
  it.each([
    ['the last one first', [d], [d, a, b, c]],
    ['two', [c, a], [c, a, b, d]],
    ['one and back', [b, b], [a, b, c, d]],
    ['the first of two taken back', [b, d, b], [d, a, b, c]],
    ['all four', [d, c, b, a], [d, c, b, a]],
  ])('%s', async (_what, presses, sent) => {
    for (const byKey of [false, true]) {
      const { card, confirm, answer, user, unmount } = mount([a, b, c, d], TOP)
      for (const id of presses) {
        if (byKey) await user.keyboard(String([a, b, c, d].indexOf(id) + 1))
        else await user.click(card(id))
      }
      await user.click(confirm())
      expect(answer.mock.calls).toEqual([[{ OrderCards: sent }]])
      unmount()
    }
  })

  it.each([
    [TOP, 'Put them on top', 'First on top: 1 card'],
    [BOTTOM, 'Put them on the bottom', 'First is highest: 1 card'],
  ])('%s: Confirm and the tray say where the cards go', async (words, said, name) => {
    const { card, confirm, tray, user } = mount([a, b, c], words)
    await user.click(card(c))
    expect(confirm()).toHaveAccessibleName(`Confirm: ${said}`)
    expect(tray('placed')).toHaveAccessibleName(name)
    expect(card(c)).toHaveFocus()
  })

  it('moves a placed card, and Start over takes every card back', async () => {
    const { card, move, shown, user } = mount([a, b, c, d], TOP)
    for (const id of [a, b, c]) await user.click(card(id))
    await user.click(move(c, 'up'))
    expect(shown('placed')).toEqual([a, c, b])
    expect(move(c, 'up')).toHaveFocus()
    await user.click(screen.getByRole('button', { name: 'Start over' }))
    expect(shown('placed')).toEqual([])
    expect(shown('rest')).toEqual([a, b, c, d])
    expect(screen.queryByRole('button', { name: 'Start over' })).toBeNull()
  })

  it('takes a dragged card before the card it lands on', async () => {
    const { container, card, tray, shown, user } = mount([a, b, c], TOP)
    await user.click(card(a))
    const dataTransfer = { setData: () => {}, effectAllowed: 'all' }
    const row = (id: ObjectId): HTMLElement =>
      must(container.querySelector<HTMLElement>(`li[data-card="${id}"]`))
    fireEvent.dragStart(row(c), { dataTransfer })
    fireEvent.drop(row(a), { dataTransfer })
    expect(shown('placed')).toEqual([c, a])
    fireEvent.dragStart(row(c), { dataTransfer })
    fireEvent.drop(tray('rest'), { dataTransfer })
    expect(shown('placed')).toEqual([a])
  })
})

describe('equal names', () => {
  it('are numbered, so a press names its own card', () => {
    const lands = fixture.view.objects.filter(
      (o) => o.zone === 'Battlefield' && o.controller === 0 && o.types.includes('Land'),
    )
    const second = must(lands.find((land, place) => lands.findIndex((o) => o.name === land.name) < place))
    const first = must(lands.find((o) => o.name === second.name))
    const { card } = mount([first.id, second.id])
    expect(card(first.id)).toHaveAccessibleName(`${first.name} 1, not placed`)
    expect(card(second.id)).toHaveAccessibleName(`${first.name} 2, not placed`)
  })

  it('leaves the names of different cards alone', () => {
    expect(mount([a, b]).card(a)).toHaveAccessibleName(`${nameOf(a)}, not placed`)
  })
})
