/** Goal: for choices of exactly one, of several, of up to some and of at least one card, from a hand, the battlefield and a long list, the prompt asks in the card's words (a sentence from min and max without them), draws the cards on offer from the views, chooses by click and by number key under the rules of one or several, keeps Confirm closed until the number is legal and sends the cards in the order chosen once, marks the table's cards on offer as targets are marked without listing them again, answers with the press on one permanent, filters a long list without losing the choice, moves focus along the cards with the arrow keys, and leaves the keys to a text field that holds words. */
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { CardsTotal, ObjectId } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, ownOf, renderDecision } from '@/test-utils/combatTable'

const fixture = fixtureOf(2)
const mine = creaturesOf(fixture, 0).slice(0, 4)
const source = must(creaturesOf(fixture, 1)[0])
const sourceName = must(fixture.view.objects.find((object) => object.id === source)).name
const nameOf = (id: ObjectId): string => must(fixture.view.objects.find((object) => object.id === id)).name
/** Seat 0's permanents on the battlefield: a list long enough to get a filter box. */
const permanents = fixture.view.objects
  .filter((object) => object.zone === 'Battlefield' && object.controller === 0)
  .map((object) => object.id)
// Each has a note of its own, so no two are equal and every card is drawn (`oneQuestion.test.tsx` has the equal ones).
for (const object of fixture.view.objects)
  if (permanents.includes(object.id)) object.note = `Card ${object.id}`

/** Copies of the first permanents in seat 0's graveyard: cards the table does not draw one by one. */
const firstFree = Math.max(...fixture.view.objects.map((object) => object.id)) + 1
const yard = permanents.slice(0, 20).map((id, at) => {
  const object = must(fixture.view.objects.find((one) => one.id === id))
  fixture.view.objects.push({ ...object, id: firstFree + at, zone: { Graveyard: 0 }, permanent: null })
  return firstFree + at
})

/** Copies of seat 0's hand in its graveyard: cards in a window; the hand's own are pressed in the hand. */
const inHand = must(fixture.view.players[0]?.hand.cards)
const hand = inHand.map((id, at) => {
  const object = must(fixture.view.objects.find((one) => one.id === id))
  fixture.view.objects.push({ ...object, id: firstFree + 100 + at, zone: { Graveyard: 0 } })
  return firstFree + 100 + at
})

function mount(from: ObjectId[], min: number, max: number, text?: string) {
  const table = renderDecision(
    { ChooseCards: { source, from, min, max, ...(text === undefined ? {} : { text }) } },
    { fixture },
  )
  const group = (): HTMLElement => screen.getByRole('group', { name: 'Cards to choose from' })
  const cards = (): HTMLElement[] => within(group()).queryAllByRole('button')
  const card = (place: number): HTMLElement => must(cards()[place])
  const confirm = (): HTMLElement => screen.getByRole('button', { name: /^Confirm(?=:|$)/ })
  const count = (): string =>
    must(table.container.querySelector('[data-slot="cards-count"]')).textContent ?? ''
  const chosen = (): ObjectId[] =>
    cards()
      .filter((c) => c.getAttribute('aria-pressed') === 'true')
      .map((c) => Number(c.getAttribute('data-candidate')))
  const sent = (): unknown => table.answer.mock.calls[0]?.[0]
  /** The table's own card of an object, which is not the prompt's. */
  const tableCard = (id: ObjectId): HTMLElement => table.card(id)
  return { ...table, group, cards, card, confirm, count, chosen, sent, tableCard }
}

/** A cost of exactly `count` cards from the hand, whose cast can be taken back. */
function renderCost(count: number) {
  const table = renderDecision(
    { ChooseCards: { source, from: hand, min: count, max: count, can_cancel: true } },
    { fixture },
  )
  return { ...table, group: () => screen.getByRole('group', { name: 'Cards to choose from' }) }
}

describe('the cards of a cost paid any number of times', () => {
  // They stand in the place of "how many times": the count says what the cards chosen leave for the X still to come.
  const counts = { source, min: 0, max: 3, text: 'Choose how many times to pay it.', x_left: [1, 3, 5, 7] }
  const paid = (from: ObjectId[], withX: boolean) => {
    const { x_left, ...plain } = counts
    const Cards = {
      source,
      from,
      min: 0,
      max: from.length,
      text: 'Exile any number of blue cards from your hand.',
      can_cancel: true,
    }
    return renderDecision(
      { ChooseNumber: withX ? { ...plain, x_left } : plain },
      {
        fixture,
        asking: { name: sourceName, question: 'How many times?', as_one: { times: 1, then: { Cards } } },
      },
    )
  }
  const count = (table: ReturnType<typeof paid>): string =>
    must(table.container.querySelector('[data-slot="cards-count"]')).textContent ?? ''

  it.each([true, false])('are asked in the words of the cost, an X after it: %s', async (withX) => {
    const table = paid(hand.slice(0, 3), withX)
    expect(table.text()).toContain(`${sourceName}: Exile any number of blue cards from your hand.`)
    expect(count(table)).toMatch(withX ? /· X up to 1$/ : /0 chosen$/)
    const cards = within(screen.getByRole('group', { name: 'Cards to choose from' })).getAllByRole('button')
    for (const at of [2, 0]) await table.user.click(must(cards[at]))
    expect(count(table)).toMatch(withX ? /· X up to 5$/ : /2 chosen$/)
    await table.user.click(screen.getByRole('button', { name: /^Confirm(?=:|$)/ }))
    expect(table.answer.mock.calls).toEqual([[{ ChooseCards: [hand[2], hand[0]] }]])
  })

  it('say why fewer are no answer where the rest of the cost needs some', async () => {
    const from = hand.slice(0, 3)
    const Cards = { source, from, min: 2, max: 3, text: 'Exile 2 or more blue cards.', can_cancel: true }
    const table = renderDecision(
      { ChooseNumber: { source, min: 2, max: 3, text: 'Choose how many times to pay it.' } },
      { fixture, asking: { name: sourceName, as_one: { times: 1, then: { Cards } } } },
    )
    const cards = within(screen.getByRole('group', { name: 'Cards to choose from' })).getAllByRole('button')
    await table.user.click(must(cards[0]))
    expect(table.text()).toContain('hoose 1 more. With fewer the rest of the cost cannot be paid.')
    expect(table.text()).not.toContain('1 of 2 chosen')
    expect(screen.getByRole('button', { name: /^Confirm(?=:|$)/ })).toBeDisabled()
    await table.user.click(must(cards[1]))
    expect(table.text()).not.toContain('cannot be paid')
    await table.user.click(screen.getByRole('button', { name: /^Confirm(?=:|$)/ }))
    expect(table.answer.mock.calls).toEqual([[{ ChooseCards: from.slice(0, 2) }]])
  })

  it('may be none, which says so', async () => {
    const table = paid(hand.slice(0, 3), true)
    await table.user.click(screen.getByRole('button', { name: 'Exile none' }))
    expect(table.answer.mock.calls).toEqual([[{ ChooseCards: [] }]])
  })
})

describe('the words', () => {
  it.each([
    ['Discard two cards.', 2, 2, 7, `${sourceName}: Discard two cards.`, 'Choose 2 of 7'],
    ['Sacrifice a creature.', 1, 1, 4, `${sourceName}: Sacrifice a creature.`, 'Choose 1 of 4'],
    [
      'Search for up to two cards.',
      0,
      2,
      7,
      `${sourceName}: Search for up to two cards.`,
      'Choose up to 2 of 7',
    ],
  ])('"%s" reads with the asker and counts "%s"', (words, min, max, total, sentence, rule) => {
    const { text, count } = mount(hand.slice(0, total), min, max, words)
    expect(text()).toContain(sentence)
    expect(count()).toBe(`${rule} · 0 chosen`)
  })

  it.each([
    [1, 1, 'Choose a card.'],
    [2, 2, 'Choose two cards.'],
    [0, 2, 'Choose up to two cards.'],
    [1, 7, 'Choose at least one card.'],
  ])('without words min %i and max %i read "%s"', (min, max, title) => {
    expect(mount(hand, min, max).text()).toContain(`${sourceName}: ${title}`)
  })

  it('tells a screen reader the numbers the card words leave out, and the keys', () => {
    const { text } = mount(hand.slice(0, 3), 1, 1, 'Discard a card.')
    expect(text()).toBe(
      `${sourceName}: Discard a card. Choose 1 of 3. Press 1 to 3 to choose a card or take it back.`,
    )
  })

  it('tells the progress as cards are chosen', async () => {
    const { text, card, user, confirm } = mount(hand, 2, 3, 'Discard cards.')
    // The question stays; how far the choice is, is heard, and the answer says it.
    const asked = `${sourceName}: Discard cards.`
    expect(confirm()).toHaveTextContent('Discard 2')
    await user.click(card(0))
    expect(text()).toBe(`${asked} ${sourceName}: 1 of 2 chosen. Choose 1 more.`)
    expect(confirm()).toBeDisabled()
    await user.click(card(1))
    expect(text()).toBe(`${asked} ${sourceName}: 2 cards chosen. Press Confirm, or choose up to 1 more.`)
    expect(confirm()).toHaveTextContent('Discard 2')
    await user.click(card(2))
    expect(text()).toBe(`${asked} ${sourceName}: 3 cards chosen. Press Confirm, or take one back.`)
    expect(confirm()).toHaveTextContent('Discard 3')
  })
})

describe('the cards on offer', () => {
  it('are drawn from the views, in the order offered, with a key for the first ten', () => {
    const { cards } = mount(hand, 1, 1)
    expect(cards().map((c) => c.getAttribute('aria-label'))).toEqual(hand.map((id) => nameOf(id)))
    expect(cards().map((c) => c.getAttribute('aria-keyshortcuts'))).toEqual([
      '1',
      '2',
      '3',
      '4',
      '5',
      '6',
      '7',
    ])
  })

  it('tell two cards of one name apart for a screen reader', () => {
    const { cards } = mount(yard.slice(0, 12), 1, 1)
    const labels = cards().map((c) => c.getAttribute('aria-label'))
    expect(new Set(labels).size).toBe(labels.length)
  })

  it('are never a second card with the id of the table: the prompt cards carry their own attribute', () => {
    const { container } = mount(hand, 1, 1)
    expect(container.querySelectorAll('[data-decision] [data-object-id]')).toHaveLength(0)
    expect(container.querySelectorAll('[data-decision] [data-candidate]')).toHaveLength(hand.length)
  })

  it('offer a card once however often the engine lists it', () => {
    const [a, b] = hand as [ObjectId, ObjectId]
    expect(mount([a, b, a], 1, 1).cards()).toHaveLength(2)
  })

  it('stand in face down for a card the view does not hold', async () => {
    const { cards, user, confirm, answer } = mount([9_999_001, hand[0] as ObjectId], 1, 1)
    expect(cards()).toHaveLength(2)
    expect(cards()[0]).toHaveTextContent('Card')
    await user.click(must(cards()[0]))
    await user.click(confirm())
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseCards: [9_999_001] })
  })

  it('have no cards to draw and a Confirm that sends none when nothing is on offer and none is asked', async () => {
    const { confirm, user, answer, count } = mount([], 0, 1)
    expect(count()).toBe('No cards to choose from')
    await user.click(confirm())
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseCards: [] })
  })
})

describe('a choice of one', () => {
  it('starts with Confirm closed and focus on the first card, which the clock would take', async () => {
    const { confirm, card } = mount(hand.slice(0, 3), 1, 1, 'Discard a card.')
    expect(confirm()).toBeDisabled()
    expect(card(0)).toHaveFocus()
  })

  it('takes a card, changes to another, takes it back and sends the card once', async () => {
    const { card, confirm, chosen, user, answer, sent } = mount(hand.slice(0, 3), 1, 1)
    await user.click(card(0))
    expect(chosen()).toEqual([hand[0]])
    expect(confirm()).toBeEnabled()
    await user.click(card(2))
    expect(chosen()).toEqual([hand[2]])
    await user.click(card(2))
    expect(chosen()).toEqual([])
    expect(confirm()).toBeDisabled()
    await user.click(card(1))
    await user.dblClick(confirm())
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseCards: [hand[1]] })
  })

  it('shows what is chosen by a check, a pressed state and data, not by colour alone', async () => {
    const { card, user } = mount(hand.slice(0, 3), 1, 1)
    await user.click(card(1))
    expect(card(1)).toHaveAttribute('aria-pressed', 'true')
    expect(card(1)).toHaveAttribute('data-chosen')
    expect(card(1).querySelector('[data-slot="chosen-mark"]')).not.toBeNull()
    expect(card(0).querySelector('[data-slot="chosen-mark"]')).toBeNull()
    // The chosen card turns from the offer's colour to the chosen one.
    expect(card(1)).toHaveClass('ring-selected')
    expect(card(1)).not.toHaveClass('ring-primary')
    expect(card(0)).not.toHaveClass('ring-selected')
  })
})

describe('a choice with different names', () => {
  it('closes a second card of a name that is chosen and opens it again when the first is put back', async () => {
    const twins = yard.filter((id) => nameOf(id) === nameOf(yard[0] as ObjectId))
    const other = yard.find((id) => nameOf(id) !== nameOf(yard[0] as ObjectId))
    const from = [...twins.slice(0, 2), other].filter((id): id is ObjectId => id !== undefined)
    if (twins.length < 2) return
    const table = renderDecision(
      {
        ChooseCards: { source, from, min: 0, max: 2, one_per_name: true },
      },
      { fixture },
    )
    const group = within(screen.getByRole('group', { name: 'Cards to choose from' }))
    const [first, second] = group.getAllByRole('button')
    await table.user.click(must(first))
    expect(must(second)).toHaveAttribute('aria-disabled', 'true')
    await table.user.click(must(first))
    expect(must(second)).not.toHaveAttribute('aria-disabled')
  })
})

describe('a choice with different powers', () => {
  it('closes a second card of a chosen group and opens it again when the first is put back', async () => {
    const from = yard.slice(0, 3)
    if (from.length < 3) return
    const table = renderDecision(
      {
        ChooseCards: { source, from, min: 0, max: 3, groups: [0, 0, 1] },
      },
      { fixture },
    )
    const group = within(screen.getByRole('group', { name: 'Cards to choose from' }))
    const [first, second, third] = group.getAllByRole('button')
    await table.user.click(must(first))
    expect(must(second)).toHaveAttribute('aria-disabled', 'true')
    expect(must(third)).not.toHaveAttribute('aria-disabled')
    await table.user.click(must(first))
    expect(must(second)).not.toHaveAttribute('aria-disabled')
  })
})

describe('a choice of one card for each kind', () => {
  it('closes a card no kind is left for', async () => {
    const from = yard.slice(0, 3)
    if (from.length < 3) return
    const table = renderDecision(
      {
        // The first is of both kinds, the others of the second alone.
        ChooseCards: { source, from, min: 2, max: 2, kinds: [0b11, 0b10, 0b10] },
      },
      { fixture },
    )
    const group = within(screen.getByRole('group', { name: 'Cards to choose from' }))
    const [first, second, third] = group.getAllByRole('button')
    await table.user.click(must(second))
    expect(must(third)).toHaveAttribute('aria-disabled', 'true')
    expect(must(first)).not.toHaveAttribute('aria-disabled')
    await table.user.click(must(first))
    expect(screen.getByRole('button', { name: /confirm/i })).toBeEnabled()
  })
})

describe('a choice of several', () => {
  it('opens Confirm at the fewest, closes the rest at the most and sends the order chosen', async () => {
    const { card, confirm, chosen, count, user, answer, sent } = mount(hand, 2, 2)
    await user.click(card(4))
    expect(confirm()).toBeDisabled()
    expect(count()).toBe('Choose 2 of 7 · 1 chosen')
    await user.click(card(1))
    expect(confirm()).toBeEnabled()
    // Chosen cards are listed in the order of the list; what is sent is in the order they were chosen.
    expect(chosen()).toEqual([hand[1], hand[4]])
    // The rest are closed, and a press on one changes nothing.
    expect(card(0)).toHaveAttribute('aria-disabled', 'true')
    await user.click(card(0))
    expect(chosen()).toEqual([hand[1], hand[4]])
    await user.click(confirm())
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseCards: [hand[4], hand[1]] })
  })

  it('reopens the rest when a card is taken back', async () => {
    const { card, confirm, user } = mount(hand, 2, 2)
    await user.click(card(0))
    await user.click(card(1))
    await user.click(card(0))
    expect(confirm()).toBeDisabled()
    expect(card(2)).not.toHaveAttribute('aria-disabled')
  })

  it.each([
    ['Sacrifice up to 2 lands.', 'Sacrifice none'],
    ['Search your library for up to 2 basic land cards.', 'Find nothing'],
    ['Untap up to two lands.', 'Untap none'],
    ['Choose up to one land card to put into your hand.', 'Put none'],
    ['Choose a spell to cast without paying its mana cost, or none.', 'Cast nothing'],
    [
      'Reveal the top 5 cards of your library. You may put any number of permanent cards from among them onto the battlefield.',
      'Put none',
    ],
    ['Look at the top 4 cards of your library. Then exile up to one of them.', 'Exile none'],
    ['Choose up to 2 creatures.', 'Choose none'],
  ])('says for "%s" on its button that a press with nothing chosen is "%s"', async (text, words) => {
    const { confirm, card, user, answer, sent } = mount(hand, 0, 2, text)
    const none = screen.getByRole('button', { name: words })
    expect(none).toBeEnabled()
    // Quiet, so a press meant for the main button that stood there does not throw the choice away.
    expect(none).toHaveAttribute('data-variant', 'outline')
    await user.click(card(0))
    expect(confirm()).toBeEnabled()
    expect(confirm()).toHaveAttribute('data-variant', 'default')
    await user.click(card(0))
    await user.click(screen.getByRole('button', { name: words }))
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseCards: [] })
  })

  it('has no Confirm for a cost its last card answers, until a button chose the cards', async () => {
    const { group, answer, user } = renderCost(2)
    expect(screen.queryByRole('button', { name: /^Confirm(?=:|$)/ })).toBeNull()
    const cards = within(group()).getAllByRole('button')
    await user.click(must(cards[0]))
    expect(screen.queryByRole('button', { name: /^Confirm(?=:|$)/ })).toBeNull()
    await user.click(must(cards[1]))
    expect(answer).toHaveBeenCalledTimes(1)
  })

  it('holds a choice of at least one to one card and keeps adding to the most on offer', async () => {
    const { card, cards, confirm, user } = mount(hand.slice(0, 3), 1, 9)
    expect(confirm()).toBeDisabled()
    await user.click(card(0))
    await user.click(card(1))
    await user.click(card(2))
    expect(confirm()).toBeEnabled()
    expect(cards().filter((c) => c.getAttribute('aria-disabled') === 'true')).toHaveLength(0)
  })

  it('never asks for more than is on offer', async () => {
    const { card, confirm, user, answer, sent } = mount(hand.slice(0, 2), 3, 3)
    await user.click(card(0))
    await user.click(card(1))
    expect(confirm()).toBeEnabled()
    await user.click(confirm())
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseCards: [hand[0], hand[1]] })
  })
})

describe('the number keys', () => {
  it('choose and take back the card at their place, and not a card that is not there', async () => {
    const { user, chosen, answer } = mount(hand.slice(0, 3), 1, 2)
    await user.keyboard('9')
    expect(chosen()).toEqual([])
    await user.keyboard('2')
    expect(chosen()).toEqual([hand[1]])
    await user.keyboard('3')
    expect(chosen()).toEqual([hand[1], hand[2]])
    await user.keyboard('1')
    expect(chosen()).toEqual([hand[1], hand[2]])
    await user.keyboard('2')
    expect(chosen()).toEqual([hand[2]])
    expect(answer).not.toHaveBeenCalled()
  })

  it('reach the first ten of a long list, with 0 for the tenth', async () => {
    const { user, chosen } = mount(yard.slice(0, 14), 0, 14)
    await user.keyboard('10')
    expect(chosen()).toEqual([yard[0], yard[9]])
  })

  it('pick from an empty search box too, and are typed once it holds words', async () => {
    const { user, chosen } = mount(yard.slice(0, 14), 0, 14)
    const field = screen.getByRole('searchbox', { name: 'Filter cards' })
    await user.click(field)
    await user.keyboard('1')
    expect(chosen()).toEqual([yard[0]])
    expect(field).toHaveValue('')
    await user.keyboard('a1')
    expect(field).toHaveValue('a1')
  })
})

describe('the keys that move along the cards', () => {
  it('give Tab one card of the list and move it with the arrow keys, Home and End', async () => {
    const { cards, user } = mount(hand, 1, 1)
    const tabbable = (): number => cards().filter((c) => c.tabIndex === 0).length
    expect(tabbable()).toBe(1)
    await user.keyboard('{ArrowRight}')
    expect(cards()[1]).toHaveFocus()
    expect(cards()[1]?.tabIndex).toBe(0)
    expect(tabbable()).toBe(1)
    await user.keyboard('{End}')
    expect(cards()[6]).toHaveFocus()
    await user.keyboard('{Home}')
    expect(cards()[0]).toHaveFocus()
  })

  it('choose the focused card with Enter and with Space', async () => {
    const { user, chosen } = mount(hand, 0, 3)
    await user.keyboard('{Enter}')
    expect(chosen()).toEqual([hand[0]])
    await user.keyboard('{ArrowRight}{ }')
    expect(chosen()).toEqual([hand[0], hand[1]])
  })
})

describe('a long list', () => {
  const long = yard

  it('gets a filter box from thirteen cards, and a short one gets none', () => {
    mount(permanents.slice(0, 12), 1, 1)
    expect(screen.queryByRole('searchbox', { name: 'Filter cards' })).toBeNull()
  })

  it('narrows to the cards whose name or type matches, and keeps the choice made out of sight', async () => {
    const { cards, user, container } = mount(long, 0, 3)
    expect(screen.getByRole('searchbox', { name: 'Filter cards' })).toBeInTheDocument()
    const all = cards().length
    expect(all).toBe(20)
    await user.click(cards()[0] as HTMLElement)
    const field = screen.getByRole('searchbox', { name: 'Filter cards' })
    await user.type(field, 'creature')
    const shown = cards().map((c) => Number(c.getAttribute('data-candidate')))
    const creatures = long.filter((id) =>
      fixture.view.objects.some((o) => o.id === id && o.types.includes('Creature')),
    )
    expect(shown).toEqual(creatures)
    // The card chosen before still counts, in sight or not.
    expect(must(container.querySelector('[data-slot="cards-count"]')).textContent).toContain('1 chosen')
    // A filter that matches nothing says so.
    await user.clear(field)
    await user.type(field, 'zzzz')
    expect(container.querySelector('[data-slot="no-match"]')).not.toBeNull()
    await user.clear(field)
    expect(cards()).toHaveLength(20)
  })

  it('gives the number keys to the cards in view', async () => {
    const { cards, user, chosen } = mount(long, 0, 3)
    const field = screen.getByRole('searchbox', { name: 'Filter cards' })
    await user.type(field, 'creature')
    const first = Number(must(cards()[0]).getAttribute('data-candidate'))
    ;(document.activeElement as HTMLElement).blur()
    await user.keyboard('1')
    expect(chosen()).toEqual([first])
  })

  it.each([
    [3, 'normal'],
    [12, 'normal'],
    [13, 'normal'],
    [20, 'normal'],
  ])('draws %i cards on offer as %s tiles (a long list whole in the overlay)', (count, size) => {
    expect(mount(yard.slice(0, count), 0, 3).card(0)).toHaveAttribute('data-size', size)
  })
})

describe('the table', () => {
  it('takes one permanent with the press on it, marked as targets are and not listed again', async () => {
    const { marks, tableCard, user, container, answer, sent } = mount(mine, 1, 1, 'Sacrifice a creature.')
    const own = ownOf(fixture)
    const expected = new Map<ObjectId, string>(own.map((id) => [id, mine.includes(id) ? 'legal' : 'dimmed']))
    expect(marks()).toEqual(expected)
    expect(container.querySelectorAll('[data-candidate]')).toHaveLength(0)
    expect(screen.queryByRole('button', { name: /^Confirm(?=:|$)/ })).toBeNull()
    expect(container.querySelector('[data-slot="press-hint"]')).toHaveTextContent('Press one on the table.')
    await user.click(tableCard(mine[1] as ObjectId))
    expect(sent()).toEqual({ ChooseCards: [mine[1]] })
    expect(answer).toHaveBeenCalledTimes(1)
  })

  it('takes as many permanents as it shows at once, past the length of a long list', async () => {
    const { container, user, tableCard, confirm, sent } = mount(permanents.slice(0, 20), 0, 2)
    expect(container.querySelectorAll('[data-candidate]')).toHaveLength(0)
    await user.click(tableCard(permanents[19] as ObjectId))
    await user.click(confirm())
    expect(sent()).toEqual({ ChooseCards: [permanents[19]] })
  })

  it('says what none is beside a pick of up to one', async () => {
    const { user, sent } = mount(mine, 0, 1, 'You may sacrifice a creature.')
    await user.click(screen.getByRole('button', { name: 'Sacrifice none' }))
    expect(sent()).toEqual({ ChooseCards: [] })
  })

  it('says that a permanent copying nothing enters as itself', async () => {
    const { user, sent } = mount(mine, 0, 1, 'Choose a creature for this to enter as a copy of.')
    expect(screen.queryByRole('button', { name: 'None' })).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Enter as itself' }))
    expect(sent()).toEqual({ ChooseCards: [] })
  })

  it('lists only the cards it does not draw, and waits for Confirm where some lie in a list', async () => {
    const { cards, user, confirm, sent } = mount([mine[0] as ObjectId, yard[0] as ObjectId], 1, 1)
    expect(cards()).toHaveLength(1)
    await user.click(must(cards()[0]))
    await user.click(confirm())
    expect(sent()).toEqual({ ChooseCards: [yard[0]] })
  })

  it('closes the table cards when the choice is full, and keeps the chosen ones to take back', async () => {
    const { marks, user, tableCard, confirm, sent } = mount(mine, 1, 2)
    await user.click(tableCard(mine[0] as ObjectId))
    await user.click(tableCard(mine[1] as ObjectId))
    const states = marks()
    expect(states.get(mine[0] as ObjectId)).toBe('selected')
    expect(states.get(mine[1] as ObjectId)).toBe('selected')
    expect(states.get(mine[2] as ObjectId)).toBe('dimmed')
    await user.click(confirm())
    expect(sent()).toEqual({ ChooseCards: [mine[0], mine[1]] })
  })

  it.each([
    [1, 1],
    [2, 2],
    [0, 3],
  ])(
    'takes %i to %i cards of the hand in the hand, by a press or its key, with no window',
    async (min, max) => {
      const { marks, tableCard, user, confirm, answer } = mount(inHand, min, max, 'Discard cards.')
      for (const id of inHand) expect(marks().get(id)).toBe('legal')
      expect(screen.queryByRole('group', { name: 'Cards to choose from' })).toBeNull()
      await user.click(tableCard(must(inHand[0])))
      if (max > 1) await user.keyboard('2')
      const taken = inHand.filter((id) => marks().get(id) === 'selected')
      expect(taken).toHaveLength(Math.min(max, 2))
      await user.click(confirm())
      const [given] = answer.mock.calls[0] as unknown as [{ ChooseCards: ObjectId[] }]
      expect([...given.ChooseCards].sort()).toEqual([...taken].sort())
    },
  )

  it('asks which of two unblocked attackers a ninjutsu cost returns and offers only those', async () => {
    const attackers = mine.slice(0, 2)
    const words = "Return an unblocked attacking creature you control to its owner's hand."
    const { text, marks, tableCard, user, sent } = mount(attackers, 1, 1, words)
    expect(text()).toContain(`${sourceName}: ${words}`)
    const offered = [...marks()].filter(([, mark]) => mark === 'legal').map(([id]) => id)
    expect(offered.sort()).toEqual([...attackers].sort())
    await user.click(tableCard(attackers[1] as ObjectId))
    expect(sent()).toEqual({ ChooseCards: [attackers[1]] })
  })
})

describe('a cost by total ("with total power 3 or more")', () => {
  it('counts the power and opens Confirm only once it is enough', async () => {
    const table = renderDecision(
      {
        ChooseCards: {
          source,
          from: mine,
          min: 1,
          max: mine.length,
          can_cancel: true,
          total: { most: 3, least: true, values: [2, 1, 1, 1], stat: 'power' },
        },
      },
      { fixture },
    )
    const count = (): string =>
      must(table.container.querySelector('[data-slot="cards-count"]')).textContent ?? ''
    const confirm = (): HTMLElement => screen.getByRole('button', { name: /^Confirm(?=:|$)/ })
    expect(count()).toBe('Total power 0 of at least 3.')
    await table.user.click(table.card(must(mine[0])))
    // Said in one place, under a question that stays, and read with it by a screen reader.
    expect(count()).toBe('Total power 2 of at least 3.')
    expect(table.text()).toContain('Total power 2 of at least 3.')
    expect(table.text()).not.toContain('1 card chosen')
    expect(confirm()).toBeDisabled()
    await table.user.click(table.card(must(mine[1])))
    expect(count()).toBe('Total power 3 of at least 3.')
    expect(confirm()).toBeEnabled()
    await table.user.click(confirm())
    expect(table.answer).toHaveBeenCalledWith({ ChooseCards: mine.slice(0, 2) })
  })
})

describe('a whole set or none ("exactly two cards", "four or more card types among them")', () => {
  const from = yard.slice(0, 4)
  const open = (total: CardsTotal) =>
    renderDecision(
      { ChooseCards: { source, from, min: 0, max: 4, text: 'Search your library for cards.', total } },
      { fixture },
    )
  const button = (name: RegExp): HTMLElement => screen.getByRole('button', { name })
  const pick = (at: number): HTMLElement =>
    must(within(screen.getByRole('group', { name: 'Cards to choose from' })).getAllByRole('button')[at])

  it.each<[string, CardsTotal, number[], string]>([
    [
      'exactly two',
      { most: 2, exact: true, or_none: true, values: [1, 1, 1, 1], stat: 'cards' },
      [0, 2],
      'Cards 1 of exactly 2, or choose none.',
    ],
    [
      'three card types',
      { most: 3, least: true, or_none: true, values: [], kinds: [3, 1, 4, 8], stat: 'card types' },
      [0, 2],
      'Card types 2 of at least 3, or choose none.',
    ],
  ])('%s: none and the whole set can be sent, nothing between', async (_what, total, picks, short) => {
    const { answer, container, user } = open(total)
    expect(button(/^Find nothing$/)).toBeEnabled()
    await user.click(pick(must(picks[0])))
    expect(button(/^Confirm(?=:|$)/)).toBeDisabled()
    expect(container.querySelector('[data-slot="cards-count"]')).toHaveTextContent(short)
    await user.click(pick(must(picks[1])))
    await user.click(button(/^Confirm(?=:|$)/))
    expect(answer).toHaveBeenCalledWith({ ChooseCards: picks.map((at) => from[at]) })
  })
})
