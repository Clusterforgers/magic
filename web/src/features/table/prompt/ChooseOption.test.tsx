/** Goal: for lists of 1 to 11 options (colors with their symbol, players with the viewer's own seat named, labels, equal labels, words of the card with what each gives) the prompt asks in the card's words, draws a button per option with its number key for the first ten, answers the index from a click or its key exactly once, starts with focus on the first option (the one the clock takes), and leaves the keys to a text field. */
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { BarredOption, ChoiceOption } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'

const source = must(creaturesOf(fixtureOf(2), 0)[0])
const sourceName = must(fixtureOf(2).view.objects.find((object) => object.id === source)).name

const labels = (count: number): ChoiceOption[] =>
  Array.from({ length: count }, (_, n) => ({ Label: `Option ${n + 1}` }))

function mount(options: ChoiceOption[], text = 'Choose a creature type.', seats = 2) {
  const table = renderDecision({ ChooseOption: { source, options, text } }, { seats })
  const list = (): HTMLElement => screen.getByRole('group', { name: 'Options' })
  const buttons = (): HTMLElement[] => within(list()).getAllByRole('button')
  return { ...table, list, buttons }
}

describe('the list', () => {
  it.each([1, 2, 5, 9, 10, 11])('of %i options has a button each and a key for the first ten', (count) => {
    const { buttons } = mount(labels(count))
    expect(buttons().map((b) => b.getAttribute('aria-label'))).toEqual(
      labels(count).map((o) => ('Label' in o ? o.Label : '')),
    )
    const keys = buttons().map((b) => b.getAttribute('aria-keyshortcuts'))
    expect(keys).toEqual(
      ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', undefined].slice(0, count).map((k) => k ?? null),
    )
    expect(
      buttons()
        .flatMap((b) => [...b.querySelectorAll('[data-slot="key-hint"]')])
        .map((k) => k.textContent),
    ).toEqual(['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].slice(0, count))
  })

  it.each([
    [3, 'Choose a creature type.', `${sourceName}: Choose a creature type. Press 1 to 3 to choose.`],
    [2, '', `${sourceName}: choose one. Press 1 or 2 to choose.`],
    [1, 'Name a card.', `${sourceName}: Name a card. Press 1 to choose it.`],
  ])('of %i with the words "%s" reads "%s"', (count, text, sentence) => {
    expect(mount(labels(count), text).text()).toBe(sentence)
  })

  it.each([
    [0, 'Heads'],
    [1, 'Tails'],
  ])('calls a coin with Heads or Tails, a coin on each, and answers %i for %s', async (index, side) => {
    const { buttons, user, answer, text } = mount(
      [{ Side: 'Heads' }, { Side: 'Tails' }],
      'Call heads or tails.',
    )
    expect(text()).toBe(`${sourceName}: Call heads or tails. Press 1 or 2 to choose.`)
    expect(buttons().map((b) => b.getAttribute('aria-label'))).toEqual(['Heads', 'Tails'])
    expect(buttons().map((b) => b.querySelectorAll('svg[aria-hidden="true"]').length)).toEqual([1, 1])
    await user.click(must(buttons()[index]))
    expect(answer.mock.calls).toEqual([[{ ChooseOption: index }]])
    expect(buttons()[index]).toHaveAccessibleName(side)
  })

  it.each([
    [
      ['Draw a card.', 'You gain 1 life.'],
      ['Khans: Draw a card.', 'Dragons: You gain 1 life.'],
    ],
    [undefined, ['Khans', 'Dragons']],
    // The card may say nothing of one of them.
    [
      ['each vote, draw a card.', ''],
      ['Khans: each vote, draw a card.', 'Dragons'],
    ],
  ])('says with a word of the card what it gives: %j', (gives, names) => {
    renderDecision(
      { ChooseOption: { source, options: [{ Label: 'Khans' }, { Label: 'Dragons' }], text: 'Choose one.' } },
      { asking: { name: sourceName, ...(gives === undefined ? {} : { gives }) } },
    )
    const buttons = within(screen.getByRole('group', { name: 'Options' })).getAllByRole('button')
    expect(buttons.map((button) => button.getAttribute('aria-label'))).toEqual(names)
  })

  it('opens a word of the card with a capital letter, as every button does', () => {
    const { buttons } = mount([{ Label: 'death' }, { Secret: 'taxes' }], 'Vote for death or taxes.')
    expect(buttons().map((button) => button.getAttribute('aria-label'))).toEqual(['Death', 'Taxes'])
  })

  it('draws a color with its symbol and a label without one', () => {
    const { buttons } = mount([{ Color: 'Red' }, { Label: 'Goblin' }])
    const dots = (b: HTMLElement): number => b.querySelectorAll('span[aria-hidden="true"]').length
    expect(buttons().map(dots)).toEqual([1, 0])
    expect(buttons().map((b) => b.getAttribute('aria-label'))).toEqual(['Red', 'Goblin'])
  })

  it("names the players, the viewer's own seat among them", () => {
    const { buttons } = mount([{ Player: 0 }, { Player: 1 }, { Player: 2 }], 'Choose a player.', 3)
    const names = buttons().map((b) => b.getAttribute('aria-label'))
    expect(names[0]).toMatch(/ \(you\)$/)
    expect(names[1]).not.toMatch(/\(you\)/)
    expect(new Set(names).size).toBe(3)
  })

  it('marks no card on the table', () => {
    expect(mount(labels(3)).marks().size).toBe(0)
  })
})

describe('answering', () => {
  it.each([
    [1, 0],
    [5, 4],
    [10, 9],
  ])('a click on button %i of 11 sends the index %i', async (place, index) => {
    const { buttons, user, answer } = mount(labels(11))
    await user.click(must(buttons()[place - 1]))
    expect(answer).toHaveBeenCalledTimes(1)
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: index })
  })

  it('answers the eleventh, which has no key, from a click', async () => {
    const { buttons, user, answer } = mount(labels(11))
    await user.click(must(buttons()[10]))
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: 10 })
  })

  it.each([
    ['1', 0],
    ['3', 2],
    ['9', 8],
    ['0', 9],
  ])('the key %s sends the index %i', async (key, index) => {
    const { user, answer } = mount(labels(11))
    await user.keyboard(key)
    expect(answer).toHaveBeenCalledTimes(1)
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: index })
  })

  it('ignores a key with no option, and answers only once', async () => {
    const { user, answer } = mount(labels(3))
    await user.keyboard('7')
    expect(answer).not.toHaveBeenCalled()
    await user.keyboard('21')
    expect(answer).toHaveBeenCalledTimes(1)
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: 1 })
  })

  it('tells equal labels apart by their place', async () => {
    const { buttons, user, answer } = mount([{ Label: 'Goblin' }, { Label: 'Goblin' }])
    await user.click(must(buttons()[1]))
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: 1 })
  })

  it('leaves the digits to a text field', async () => {
    const { user, answer } = mount(labels(3))
    const field = document.createElement('input')
    document.body.append(field)
    field.focus()
    await user.keyboard('12')
    field.remove()
    expect(answer).not.toHaveBeenCalled()
  })
})

describe('focus', () => {
  it('starts on the first option, so Enter at once takes what the clock takes', async () => {
    const { buttons, user, answer } = mount(labels(4))
    expect(buttons()[0]).toHaveFocus()
    await user.keyboard('{Enter}')
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: 0 })
  })
})

describe('a long list (a card name)', () => {
  const names = (count: number): ChoiceOption[] =>
    Array.from({ length: count }, (_, n) => ({ Label: `Card ${n + 1}` }))
  const field = (): HTMLElement => screen.getByRole('searchbox', { name: 'Filter options' })

  it.each([1, 11, 12])('of %i has no filter field', (count) => {
    mount(names(count))
    expect(screen.queryByRole('searchbox', { name: 'Filter options' })).toBeNull()
  })

  it('of 40 has a filter that narrows the buttons and answers with the index in the whole list', async () => {
    const { buttons, user, answer } = mount(names(40))
    expect(buttons()).toHaveLength(40)
    await user.type(field(), 'card 27')
    expect(buttons().map((b) => b.getAttribute('aria-label'))).toEqual(['Card 27'])
    await user.click(must(buttons()[0]))
    expect(answer).toHaveBeenCalledTimes(1)
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseOption: 26 })
  })

  it('keeps every button when the filter is empty and none when nothing matches', async () => {
    const { list, user } = mount(names(15))
    await user.type(field(), 'zzz')
    expect(within(list()).queryAllByRole('button')).toHaveLength(0)
    await user.clear(field())
    expect(within(list()).getAllByRole('button')).toHaveLength(15)
  })

  it('leaves the digits to the filter field', async () => {
    const { user, answer } = mount(names(15))
    await user.type(field(), '12')
    expect(answer).not.toHaveBeenCalled()
  })
})

describe('a long list', () => {
  const TYPES = [
    'Advisor',
    'Aenar',
    'Ally',
    'Angel',
    'Ape',
    'Archer',
    'Art',
    'Bat',
    'Bird',
    'Boar',
    'Cat',
    'Dog',
  ]

  it("starts with the types of the viewer's own cards and answers their place in the whole list", async () => {
    const fixture = fixtureOf(2)
    const mine = fixture.view.objects.filter((one) => one.owner === 0 && one.id !== source)
    const type = must(mine.flatMap((one) => one.subtypes).at(0))
    const { buttons, user, answer } = mount([...TYPES, type, 'Zubera'].map((label) => ({ Label: label })))
    expect(buttons()[0]).toHaveAccessibleName(type)
    expect(buttons().at(-1)).toHaveAccessibleName('Zubera')
    expect(buttons()).toHaveLength(14)
    await user.keyboard('1')
    expect(answer.mock.calls).toEqual([[{ ChooseOption: 12 }]])
  })
})

describe('an option that cannot be chosen', () => {
  const EVOKE: BarredOption = {
    at: 0,
    option: { Label: '{4}{B}' },
    why: { Mana: { cost: [{ Generic: 4 }, { Colored: 'Black' }], at_hand: 2 } },
    short: [{ Generic: 3 }],
  }
  it.each([1, 2, 4])(
    'stands at its place beside %i others, takes no key and is not pressed',
    async (count) => {
      const table = renderDecision(
        { ChooseOption: { source, options: labels(count), text: 'Cast it how?', barred: [EVOKE] } },
        { seats: 2 },
      )
      const { user, answer, container } = table
      const list = screen.getByRole('group', { name: 'Options' })
      expect(list.firstElementChild).toHaveTextContent('{4}{B}, not now: Needs {3} more')
      expect(list).toHaveAccessibleDescription(/needs \{3\} more/iu)
      const usable = within(list).getAllByRole('button')
      expect(usable).toHaveLength(count)
      expect(usable[0]).toHaveFocus()
      await user.click(must(container.querySelector('[data-slot="barred-line"]')))
      expect(answer).not.toHaveBeenCalled()
      await user.keyboard('1')
      expect(answer.mock.calls).toEqual([[{ ChooseOption: 0 }]])
    },
  )
})
