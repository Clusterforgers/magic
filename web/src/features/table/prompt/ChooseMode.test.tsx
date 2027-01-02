/** Goal: the modes stand beside the picture of the card they are modes of; for a choice of one mode, of several, of up to some and of a repeating mode (a spell that can be taken back and a trigger that cannot), the prompt asks in the card's words, answers the indices of the modes (not their places) in the order on the card, closes the rest when the most are chosen, sends Cancel only when allowed, starts with focus on what the clock would do, takes number keys and leaves them to a text field. */
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ManaCost, ModeOption, ModeOptions } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'

// The indices differ from the places on purpose.
const MODES: ModeOption[] = [
  { index: 1, label: 'Deal 2 damage' },
  { index: 3, label: 'Counter a spell' },
  { index: 4, label: null },
  { index: 6, label: 'Draw a card' },
]

const fixture = fixtureOf(2)
const spell = must(fixture.view.objects.find((o) => o.zone === 'Stack' && o.controller === 0))
const creature = must(creaturesOf(fixture, 0)[0])

function mount(over: Partial<ModeOptions> = {}, source = spell.id) {
  const options: ModeOptions = {
    source,
    modes: MODES,
    min: 1,
    max: 1,
    repeat: false,
    can_cancel: true,
    ...over,
  }
  const table = renderDecision({ ChooseMode: options })
  const list = (): HTMLElement => screen.getByRole('group', { name: 'Modes' })
  const mode = (place: number): HTMLElement => must(within(list()).getAllByRole('button')[place])
  const confirm = (): HTMLElement | null =>
    screen.queryByRole('button', { name: /^(Confirm modes|Choose none)$/ })
  const sent = (): unknown => table.answer.mock.calls[0]?.[0]
  return { ...table, options, list, mode, confirm, sent }
}

describe('one mode', () => {
  it('asks in words, never names a mode by its place and gives each its key', () => {
    const { text, mode } = mount()
    expect(text()).toBe(`${spell.name}: choose one. Press 1 to 4 to choose.`)
    expect(within(mode(2)).getByText('A mode the card describes')).toBeInTheDocument()
    expect([0, 1, 2, 3].map((n) => mode(n).getAttribute('aria-keyshortcuts'))).toEqual(['1', '2', '3', '4'])
  })

  it.each([
    [0, 1],
    [1, 3],
    [2, 4],
    [3, 6],
  ])('a click on the mode at place %i answers its index %i at once', async (place, index) => {
    const { mode, user, answer, sent } = mount()
    await user.click(mode(place))
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseMode: { Modes: [index] } })
  })

  it('answers from a number key, once, and not from a key with no mode', async () => {
    const { user, answer, sent } = mount()
    await user.keyboard('9')
    expect(answer).not.toHaveBeenCalled()
    await user.keyboard('42')
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseMode: { Modes: [6] } })
  })

  it('has no Confirm and no Undo', () => {
    const { confirm } = mount()
    expect(confirm()).toBeNull()
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull()
  })

  it('leaves the digits to a text field', async () => {
    const { user, answer } = mount()
    const field = document.createElement('input')
    document.body.append(field)
    field.focus()
    await user.keyboard('1')
    field.remove()
    expect(answer).not.toHaveBeenCalled()
  })

  it('marks no card on the table', () => {
    expect(mount().marks().size).toBe(0)
  })
})

describe('up to one mode', () => {
  it('answers with the press on a mode, and has a None instead of a Confirm', async () => {
    const { user, mode, sent } = mount({ min: 0, max: 1 })
    expect(screen.queryByRole('button', { name: 'Confirm modes' })).toBeNull()
    expect(screen.getByRole('button', { name: 'No mode' })).toBeInTheDocument()
    await user.click(mode(1))
    expect(sent()).toEqual({ ChooseMode: { Modes: [3] } })
  })

  it('takes none', async () => {
    const { user, sent } = mount({ min: 0, max: 1 })
    await user.click(screen.getByRole('button', { name: 'No mode' }))
    expect(sent()).toEqual({ ChooseMode: { Modes: [] } })
  })
})

describe('a mode that cannot be chosen', () => {
  const barred: ModeOptions['barred'] = [
    { index: 0, label: 'Destroy target land', why: 'NoTarget' },
    { index: 2, label: 'Gain 3 life', why: 'Used' },
    { index: 5, label: 'Draw five cards', why: 'Cost' },
    { index: 7, label: 'Destroy target artifact', why: { XTarget: { most: 2 } } },
    { index: 8, label: 'Exile target artifact', why: { XTarget: { most: 0 } } },
  ]

  it('stands at its place on the card with its reason, takes no press and no key', async () => {
    const { list, user, sent } = mount({ barred })
    const lines = [...list().querySelectorAll('button, [data-slot="mode-barred"]')]
    expect(lines.map((line) => line.tagName)).toEqual([
      'P',
      'BUTTON',
      'P',
      'BUTTON',
      'BUTTON',
      'P',
      'BUTTON',
      'P',
      'P',
    ])
    const told = [...list().querySelectorAll('[data-slot="mode-barred"]')].map((line) => line.textContent)
    expect(told).toEqual([
      'Destroy target landNo legal target',
      'Gain 3 lifeAlready chosen',
      "Draw five cardsCan't pay",
      'Destroy target artifactNo target for X up to 2',
      'Exile target artifactNo target for X = 0',
    ])
    await user.keyboard('1')
    expect(sent()).toEqual({ ChooseMode: { Modes: [1] } })
  })
})

describe('backing out', () => {
  it('Cancel the spell sends Undo and takes focus first, as the clock would', async () => {
    const { user, answer, sent } = mount()
    const cancel = screen.getByRole('button', { name: 'Cancel the spell' })
    expect(cancel).toHaveFocus()
    await user.keyboard('{Enter}')
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual('Undo')
  })

  it('names the ability when a permanent asks', () => {
    mount({}, creature)
    expect(screen.getByRole('button', { name: 'Cancel the ability' })).toBeInTheDocument()
  })

  it('has no way out for a trigger, and focus starts on the first mode', async () => {
    const { mode, user, sent } = mount({ can_cancel: false }, creature)
    expect(screen.queryByRole('button', { name: /^Cancel/ })).toBeNull()
    expect(mode(0)).toHaveFocus()
    await user.keyboard('{Enter}')
    expect(sent()).toEqual({ ChooseMode: { Modes: [1] } })
  })
})

describe('several modes', () => {
  const two = { min: 2, max: 2 }

  it('asks for two, tells the progress and answers with the last, in the order on the card and without a Confirm', async () => {
    const { text, mode, confirm, user, answer, sent } = mount(two)
    expect(text()).toBe(`${spell.name}: choose two modes. Press 1 to 4 to choose a mode or take it back.`)
    expect(confirm()).toBeNull()
    await user.click(mode(3))
    expect(text()).toContain('1 of 2 modes chosen. Choose 1 more.')
    expect(confirm()).toBeNull()
    await user.click(mode(0))
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseMode: { Modes: [1, 6] } })
  })

  it('waits for Confirm where the choice cannot be taken back', async () => {
    const { text, mode, confirm, user, answer, sent } = mount({ ...two, can_cancel: false })
    expect(confirm()).toHaveAttribute('disabled')
    await user.click(mode(3))
    await user.click(mode(0))
    expect(text()).toContain('2 modes chosen. Confirm the modes, or take one back.')
    expect(answer).not.toHaveBeenCalled()
    await user.click(must(confirm()))
    expect(sent()).toEqual({ ChooseMode: { Modes: [1, 6] } })
  })

  it('takes a chosen mode back with a second press, and closes the rest when the most are chosen', async () => {
    const { mode, user } = mount(two)
    await user.click(mode(0))
    await user.click(mode(1))
    const closed = (n: number): boolean => mode(n).getAttribute('aria-disabled') === 'true'
    expect([closed(2), closed(3), closed(0), closed(1)]).toEqual([true, true, false, false])
    expect([0, 1, 2, 3].map((n) => mode(n).getAttribute('aria-pressed'))).toEqual([
      'true',
      'true',
      'false',
      'false',
    ])
    await user.click(mode(1))
    expect([closed(2), closed(3)]).toEqual([false, false])
    expect(mode(1)).toHaveAttribute('aria-pressed', 'false')
  })

  it('toggles from the number keys', async () => {
    const { user, sent, answer } = mount(two)
    // The second mode of two answers, so the third key does nothing.
    await user.keyboard('2')
    expect(sent()).toBeUndefined()
    await user.keyboard('13')
    expect(answer).toHaveBeenCalledTimes(1)
    expect(sent()).toEqual({ ChooseMode: { Modes: [1, 3] } })
  })

  it('confirms none when up to two are asked for', async () => {
    const { text, confirm, user, sent } = mount({ min: 0, max: 2 })
    expect(text()).toContain('choose up to two modes, or none.')
    expect(confirm()).not.toHaveAttribute('disabled')
    await user.click(must(confirm()))
    expect(sent()).toEqual({ ChooseMode: { Modes: [] } })
  })
})

describe('a mode that may repeat', () => {
  it('is chosen again by each press, counted, taken back by Undo and sent each time', async () => {
    const { mode, user, confirm, text, sent } = mount({
      min: 3,
      max: 3,
      repeat: true,
      modes: MODES.slice(0, 2),
    })
    expect(text()).toContain('choose three modes, a mode more than once if you like.')
    await user.click(mode(1))
    await user.click(mode(1))
    expect(mode(1)).toHaveTextContent('x2')
    expect(confirm()).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Undo' }))
    expect(mode(1)).not.toHaveTextContent('x2')
    await user.click(mode(1))
    expect(sent()).toBeUndefined()
    await user.click(mode(1))
    expect(sent()).toEqual({ ChooseMode: { Modes: [3, 3, 3] } })
  })
})

describe('the picture', () => {
  it.each([
    [1, 1],
    [2, 2],
  ])('stands beside the modes for a choice of %i to %i, the card the modes are of', (min, max) => {
    const { list } = mount({ min, max })
    const choice = must(list().closest<HTMLElement>('[data-slot="mode-choice"]'))
    const picture = must(choice.querySelector<HTMLElement>('[data-slot="prompt-picture"]'))
    expect(picture.getAttribute('aria-hidden')).toBe('true')
    expect(picture.compareDocumentPosition(list()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(within(picture).getByText(spell.name)).toBeInTheDocument()
  })
})

describe('modes that cost', () => {
  const red = (generic: number): ManaCost => [{ Generic: generic }, { Colored: 'Red' }]
  const totals = [
    { modes: [], mana: red(0) },
    { modes: [1], mana: red(1) },
    { modes: [3], mana: red(3) },
    { modes: [1, 3], mana: red(4) },
  ]
  const total = () => screen.queryByLabelText(/^Total cost/)?.getAttribute('aria-label')

  it('show the total cost with those chosen, whatever the order of the presses', async () => {
    const { mode, user } = mount({ modes: MODES.slice(0, 2), max: 3, can_cancel: false, totals })
    const seen = [total()]
    for (const place of [1, 0, 1]) {
      await user.click(mode(place))
      seen.push(total())
    }
    expect(new Set(seen).size).toBe(4)
    expect(seen.map((words) => words?.includes('4'))).toEqual([false, false, true, false])
  })

  it('show none where the server gives none', () => {
    mount({ max: 3 })
    expect(total()).toBeUndefined()
  })
})

describe('none or the most', () => {
  it('confirms none and two, and not one', async () => {
    const { mode, confirm, user, sent, text } = mount({
      min: 0,
      max: 2,
      none_or_most: true,
      can_cancel: false,
    })
    expect(text()).toContain('choose two modes, or none.')
    expect(confirm()).toBeEnabled()
    await user.click(mode(0))
    expect(confirm()).toBeDisabled()
    await user.click(mode(3))
    expect(confirm()).toBeEnabled()
    await user.click(must(confirm()))
    expect(sent()).toEqual({ ChooseMode: { Modes: [1, 6] } })
  })
})
