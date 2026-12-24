/** Goal: a surveil, a scry asked as a choice of cards and a separation into two piles of 2 to 5 cards are drawn in two named trays, a press or the card's number moves a card between them and keeps focus, each tray keeps the order looked at, Confirm says what it does and sends the cards that go as one ChooseCards answer; one card of a scry or surveil is one press; a choice of hand cards in the same words and a search stay plain picks. */
import { screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Answer, ObjectId } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf } from '@/test-utils/combatTable'
import { renderTable } from '@/test-utils/tableHarness'
import { LOOKED_MOMENTS } from '../dev/lookedPrompts'
import { CARRY_OVER } from './carryOver'

const SCRY = 'Put any number of the cards on the bottom of your library.'
const SURVEIL = 'Put any number of the cards into your graveyard.'
const PILES = 'Separate the cards into two piles: choose the cards of the first pile.'
const FACES =
  'Separate the cards into a face-down pile and a face-up pile: choose the cards of the face-down pile.'

const fixture = must(LOOKED_MOMENTS['scry'])(fixtureOf(2))
const library = fixture.view.objects
  .filter((o) => typeof o.zone === 'object' && 'Library' in o.zone)
  .map((o) => o.id)
const source = must(creaturesOf(fixture, 0)[0])
const nameOf = (id: ObjectId): string => must(fixture.view.objects.find((o) => o.id === id)).name
const sourceName = nameOf(source)

function mount(from: ObjectId[], words = SURVEIL) {
  const answer = vi.fn((_answer: Answer) => true)
  const table = renderTable({
    fixture,
    session: { answer },
    state: (state) => ({
      ...state,
      pending: {
        id: 7,
        decision: {
          player: 0,
          kind: { ChooseCards: { source, from, min: 0, max: from.length, text: words } },
        },
      },
    }),
  })
  const root = table.container
  const card = (id: ObjectId): HTMLElement =>
    must(root.querySelector<HTMLElement>(`button[data-candidate="${id}"]`), `card ${id}`)
  const tray = (slot: 'top' | 'away'): HTMLElement =>
    must(root.querySelector<HTMLElement>(`[data-slot="look-${slot}"]`))
  const inTray = (slot: 'top' | 'away'): ObjectId[] =>
    [...tray(slot).querySelectorAll('button[data-candidate]')].map((b) =>
      Number(b.getAttribute('data-candidate')),
    )
  const text = (): string => must(root.querySelector('[data-slot="prompt-text"]')).textContent ?? ''
  const confirm = (): HTMLElement => screen.getByRole('button', { name: /^Confirm/ })
  return { ...table, answer, card, tray, inTray, text, confirm, root }
}

describe.each([
  ['a surveil', SURVEIL, 'On top', 'In the graveyard', 'Put 1 in the graveyard', 'Keep all 5 on top'],
  ['a scry', SCRY, 'On top', 'On the bottom', 'Put 1 on the bottom', 'Keep all 5 on top'],
  ['two piles', PILES, 'Pile 2', 'Pile 1', 'Make piles of 1 and 4', 'Make piles of 0 and 5'],
  [
    'two piles by face',
    FACES,
    'Face-up pile',
    'Face-down pile',
    'Make piles of 1 and 4',
    'Make piles of 0 and 5',
  ],
])('%s', (_what, words, stay, go, one, none) => {
  it('starts with every card in one tray and says what each answer does', async () => {
    const cards = library.slice(0, 5)
    const { inTray, tray, card, confirm, user, answer, text } = mount(cards, words)
    expect(text()).toContain(`${sourceName}: ${words}`)
    expect(inTray('top')).toEqual(cards)
    expect(inTray('away')).toEqual([])
    expect(tray('top')).toHaveAccessibleName(`${stay}: 5 cards`)
    expect(tray('away')).toHaveAccessibleName(`${go}: no cards`)
    expect(confirm()).toHaveAccessibleName(`Confirm: ${none}`)
    await user.click(card(must(cards[2])))
    expect(tray('away')).toHaveAccessibleName(`${go}: 1 card`)
    expect(card(must(cards[2]))).toHaveAccessibleName(
      `${nameOf(must(cards[2]))}, ${go.toLowerCase()}, card 3 of 5`,
    )
    expect(confirm()).toHaveTextContent(one)
    await user.dblClick(confirm())
    expect(answer.mock.calls).toEqual([[{ ChooseCards: [cards[2]] }]])
  })
})

describe('one card', () => {
  let now = 1000
  beforeEach(() => {
    now = 1000
    vi.spyOn(performance, 'now').mockImplementation(() => now)
  })
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it.each([
    [SURVEIL, 'Keep .* on top', []],
    [SURVEIL, 'Send .* to the graveyard', [library[0]]],
    [SCRY, 'Keep .* on top', []],
    [SCRY, 'Send .* to the bottom', [library[0]]],
  ])('%s: "%s" is one press', async (words, name, sent) => {
    const { user, answer } = mount(library.slice(0, 1), words)
    now += CARRY_OVER + 1
    await user.click(screen.getByRole('button', { name: new RegExp(name) }))
    expect(answer.mock.calls).toEqual([[{ ChooseCards: sent }]])
  })

  it('of two piles still takes a pile and Confirm: neither answer is the usual one', () => {
    expect(mount(library.slice(0, 1), PILES).confirm()).toHaveTextContent('Make piles of 0 and 1')
  })
})

describe('moving cards', () => {
  // Each case presses the cards at these places (0 is the top card) and expects those places to be sent, in library order.
  it.each([
    ['the top card', [0], [0]],
    ['the third then the first, sent in library order', [2, 0], [0, 2]],
    ['a card and back again', [1, 1], []],
    ['every card of five', [4, 3, 2, 1, 0], [0, 1, 2, 3, 4]],
  ])('%s', async (_what, presses, sent) => {
    const cards = library.slice(0, 5)
    for (const byKey of [false, true]) {
      const { card, inTray, confirm, user, answer, unmount } = mount(cards)
      for (const place of presses) {
        if (byKey) await user.keyboard(String(place + 1))
        else {
          await user.click(card(must(cards[place])))
          expect(card(must(cards[place]))).toHaveFocus()
        }
      }
      const away = sent.map((place) => must(cards[place]))
      expect(inTray('away')).toEqual(away)
      expect(inTray('top')).toEqual(cards.filter((id) => !away.includes(id)))
      await user.click(confirm())
      expect(answer.mock.calls).toEqual([[{ ChooseCards: away }]])
      unmount()
    }
  })

  it('has focus on the first card, so Space moves it at once', async () => {
    const cards = library.slice(0, 3)
    const { card, user, inTray } = mount(cards)
    expect(card(must(cards[0]))).toHaveFocus()
    await user.keyboard(' ')
    expect(inTray('away')).toEqual([cards[0]])
  })

  it('leaves the digits to a text field', async () => {
    const cards = library.slice(0, 3)
    const { user, inTray } = mount(cards)
    const field = document.createElement('input')
    document.body.append(field)
    field.focus()
    await user.keyboard('1')
    field.remove()
    expect(inTray('top')).toEqual(cards)
  })
})

describe('what is not a split', () => {
  it.each([
    ['cards of a hand asked in the same words', must(fixture.view.players[0]?.hand.cards).slice(0, 3), SCRY],
    ['a search of the library', library.slice(0, 3), 'Search your library for up to two cards.'],
  ])('%s', (_what, from, words) => {
    expect(mount(from, words).root.querySelector('[data-slot="look-trays"]')).toBeNull()
  })
})
