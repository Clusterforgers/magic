/** Goal: a scry of 2 to 5 cards starts with every card in the tray on top in the order looked at; a press or the card's number sends it to the other tray and back, last there; a card moves within its tray by its buttons or Alt with the arrows and is dragged between the trays and into place; Confirm says what it does and sends both trays once in the order shown; a scry of one card is one press, on the button or its key. */
import { fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ObjectId } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'
import { CARRY_OVER } from './carryOver'

const fixture = fixtureOf(2)
const hand = must(fixture.view.players[0]?.hand.cards)
const source = must(creaturesOf(fixture, 1)[0])
const nameOf = (id: ObjectId): string => must(fixture.view.objects.find((o) => o.id === id)).name

function mount(count: number) {
  const cards = hand.slice(0, count)
  const table = renderDecision({ Scry: { source, cards } })
  const tray = (name: 'top' | 'bottom'): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`[data-slot="scry-${name}"]`))
  const shown = (name: 'top' | 'bottom'): ObjectId[] =>
    [...tray(name).querySelectorAll('li[data-card]')].map((row) => Number(row.getAttribute('data-card')))
  const card = (id: ObjectId): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`button[data-candidate="${id}"]`))
  const move = (id: ObjectId, way: 'up' | 'down'): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`button[data-card="${id}"][data-move="${way}"]`))
  const row = (id: ObjectId): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`li[data-card="${id}"]`))
  const confirm = (): HTMLElement => screen.getByRole('button', { name: /^Confirm/ })
  const drag = (id: ObjectId, onto: HTMLElement): void => {
    const dataTransfer = { setData: () => {}, getData: () => '', effectAllowed: 'all' }
    fireEvent.dragStart(row(id), { dataTransfer })
    fireEvent.drop(onto, { dataTransfer })
  }
  return { ...table, cards, tray, shown, card, move, row, confirm, drag }
}

describe.each([2, 3, 4, 5])('a scry of %i cards', (count) => {
  it('starts with every card on top, says so, and Confirm sends them once in that order', async () => {
    const { cards, shown, confirm, answer, user } = mount(count)
    expect(shown('top')).toEqual(cards)
    expect(shown('bottom')).toEqual([])
    expect(confirm()).toHaveAccessibleName(`Confirm: Keep all ${count} on top`)
    expect(screen.queryByRole('button', { name: 'Original order' })).toBeNull()
    await user.dblClick(confirm())
    expect(answer.mock.calls).toEqual([[{ Scry: { top: cards, bottom: [] } }]])
  })

  it('sends every card to the bottom by a press each, in the order they were pressed', async () => {
    const { cards, shown, card, confirm, answer, user } = mount(count)
    for (const [at, id] of cards.entries()) {
      await user.click(card(id))
      expect(confirm()).toHaveTextContent(
        at + 1 === count ? `Put all ${count} on the bottom` : `Put ${at + 1} on the bottom`,
      )
    }
    expect(shown('top')).toEqual([])
    expect(shown('bottom')).toEqual(cards)
    await user.click(confirm())
    expect(answer.mock.calls).toEqual([[{ Scry: { top: [], bottom: cards } }]])
  })

  it('keeps the order of both trays when the cards are split and reordered', async () => {
    const { cards, shown, card, move, confirm, answer, user } = mount(count)
    const [first, ...rest] = cards
    await user.click(card(must(first)))
    const last = rest.at(-1)
    if (last !== undefined && rest.length > 1) await user.click(move(last, 'up'))
    const top = rest.length > 1 ? [...rest.slice(0, -2), must(last), must(rest.at(-2))] : rest
    expect(shown('top')).toEqual(top)
    await user.click(confirm())
    expect(answer.mock.calls).toEqual([[{ Scry: { top, bottom: [must(first)] } }]])
  })
})

describe('a scry of one card', () => {
  let now = 1000
  beforeEach(() => {
    now = 1000
    vi.spyOn(performance, 'now').mockImplementation(() => now)
  })
  afterEach(() => {
    vi.restoreAllMocks()
  })
  const [only] = hand as [ObjectId]
  const KEPT = { Scry: { top: [only], bottom: [] } }
  const SENT = { Scry: { top: [], bottom: [only] } }

  it.each([
    [`Keep ${nameOf(only)} on top`, 'k', KEPT],
    [`Send ${nameOf(only)} to the bottom`, 's', SENT],
  ])('"%s" is one press, or the key %s', async (name, key, expected) => {
    for (const byKey of [false, true]) {
      const { answer, user, unmount } = mount(1)
      expect(screen.queryByRole('button', { name: /^Confirm/ })).toBeNull()
      now += CARRY_OVER + 1
      if (byKey) await user.keyboard(key)
      else await user.click(screen.getByRole('button', { name }))
      expect(answer.mock.calls).toEqual([[expected]])
      unmount()
    }
  })

  it('takes no press that was on its way when the window opened', async () => {
    const { answer, user } = mount(1)
    now += CARRY_OVER - 1
    await user.click(screen.getByRole('button', { name: /^Send/ }))
    expect(answer).not.toHaveBeenCalled()
    now += 2
    await user.click(screen.getByRole('button', { name: /^Send/ }))
    expect(answer).toHaveBeenCalledTimes(1)
  })
})

describe('the controls', () => {
  it('sends a card across and back, keeping focus on it, and a screen reader hears where it went', async () => {
    const { cards, card, user, container, shown } = mount(3)
    const [a, b] = cards as [ObjectId, ObjectId, ObjectId]
    expect(card(b)).toHaveAccessibleName(`Send ${nameOf(b)} to the bottom`)
    await user.click(card(b))
    expect(card(b)).toHaveFocus()
    expect(card(b)).toHaveAccessibleName(`Send ${nameOf(b)} to the top`)
    expect(container).toHaveTextContent(`${nameOf(b)} is on the bottom, now 1st of 1`)
    await user.click(card(a))
    expect(shown('bottom')).toEqual([b, a])
    await user.click(card(b))
    expect(shown('top')).toEqual([cards[2], b])
  })

  it('is no toggle: a card has a place, not a mark', () => {
    const { cards, card } = mount(3)
    for (const id of cards) expect(card(id)).not.toHaveAttribute('aria-pressed')
  })

  it('has no move past either end of a tray', () => {
    const { cards, move } = mount(3)
    expect(move(must(cards[0]), 'up')).toHaveAttribute('aria-disabled', 'true')
    expect(move(must(cards[2]), 'down')).toHaveAttribute('aria-disabled', 'true')
    expect(move(must(cards[1]), 'up')).not.toHaveAttribute('aria-disabled', 'true')
  })

  it('moves the focused card with Alt and the arrows', async () => {
    const { cards, card, shown, user } = mount(3)
    card(must(cards[0])).focus()
    await user.keyboard('{Alt>}{ArrowRight}{/Alt}')
    expect(shown('top')).toEqual([cards[1], cards[0], cards[2]])
    await user.keyboard('{Alt>}{ArrowLeft}{/Alt}')
    expect(shown('top')).toEqual(cards)
  })

  it('sends the card looked at in that place with its number key', async () => {
    const { cards, shown, user } = mount(4)
    await user.keyboard('24')
    expect(shown('top')).toEqual([cards[0], cards[2]])
    expect(shown('bottom')).toEqual([cards[1], cards[3]])
    await user.keyboard('2')
    expect(shown('bottom')).toEqual([cards[3]])
  })

  it('puts everything back with Original order, which is there only when there is something to put back', async () => {
    const { cards, card, shown, user } = mount(3)
    await user.click(card(must(cards[0])))
    await user.click(screen.getByRole('button', { name: 'Original order' }))
    expect(shown('top')).toEqual(cards)
    expect(shown('bottom')).toEqual([])
    expect(screen.queryByRole('button', { name: 'Original order' })).toBeNull()
  })

  it('names the trays with their number of cards', async () => {
    const { cards, card, container, user } = mount(3)
    await user.click(card(must(cards[0])))
    const groups = within(container)
    expect(groups.getByRole('group', { name: 'On top: 2 cards' })).toBeInTheDocument()
    expect(groups.getByRole('group', { name: 'On the bottom: 1 card' })).toBeInTheDocument()
  })
})

describe('dragging', () => {
  it('drops a card on the other tray, last there', () => {
    const { cards, tray, drag, shown } = mount(3)
    drag(must(cards[0]), tray('bottom'))
    expect(shown('top')).toEqual([cards[1], cards[2]])
    expect(shown('bottom')).toEqual([cards[0]])
  })

  it('drops a card before the card it lands on, in either tray', () => {
    const { cards, tray, row, drag, shown } = mount(4)
    const [a, b, c, d] = cards as [ObjectId, ObjectId, ObjectId, ObjectId]
    drag(d, row(a))
    expect(shown('top')).toEqual([d, a, b, c])
    drag(c, tray('bottom'))
    drag(a, tray('bottom'))
    drag(b, row(c))
    expect(shown('top')).toEqual([d])
    expect(shown('bottom')).toEqual([b, c, a])
  })
})
