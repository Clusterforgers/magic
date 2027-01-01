/** Goal: for ranges with and without a limit, left-out numbers and a cancel, the ChooseNumber prompt names its field by the card's words, reads the range once (not again when the words give it), starts in the field on the smallest allowed number, steps by buttons, arrows and slider over left-out numbers, takes a typed number, keeps Confirm off with the reason for a number not allowed, answers once with the number (Enter or Confirm) or Cancel, shows the total cost for an X, says with each number of extra costs what it leaves for an X still to come, and goes on from an X held at 0 with one press or back; the first numbers of a wide range are answered by one press, those beyond by the field, which a digit opens too. */
import { act, fireEvent, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { NumberOptions } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'
import { cost } from '@/test-utils/mana'

const source = must(creaturesOf(fixtureOf(2), 0)[0])
const sourceName = must(fixtureOf(2).view.objects.find((object) => object.id === source)).name
const X = 'Choose a value for X.'

function mount(given: Partial<NumberOptions> = {}) {
  const options: NumberOptions = { source, min: 0, max: 5, text: X, ...given }
  const table = renderDecision({ ChooseNumber: options })
  const field = (): HTMLInputElement =>
    screen.getByRole('spinbutton', { name: options.text || 'Number' }) as HTMLInputElement
  const confirm = (): HTMLElement =>
    must(table.container.querySelector<HTMLElement>('[data-slot="number-confirm"]'))
  return { ...table, options, field, confirm }
}

describe('the field', () => {
  it.each<[string, Partial<NumberOptions>, string]>([
    ['from 0', {}, '0'],
    ['from 2', { min: 2 }, '2'],
    ['past a left-out smallest number', { except: [0] }, '1'],
  ])('starts %s, focused, on the smallest allowed number', (_what, given, start) => {
    const { field } = mount(given)
    expect(field().value).toBe(start)
    expect(field()).toHaveFocus()
  })

  it.each([
    [X, X],
    ['Choose how many times to pay Multikicker {G}.', 'Choose how many times to pay Multikicker {G}.'],
    ['', 'Number'],
  ])('is named by the words "%s"', (text, name) => {
    mount({ text })
    expect(screen.getByRole('spinbutton', { name })).toBeInTheDocument()
  })

  it('asks in the card words and reads the range to a screen reader', () => {
    expect(mount({ except: [2] }).text()).toBe(`${sourceName}: ${X} From 0 to 5, except 2.`)
  })

  it.each<[string, Partial<NumberOptions>, string]>([
    ['words that give the range read it once', { max: 2 }, ''],
    ['a left-out number is still read', { max: 2, except: [1] }, ' From 0 to 2, except 1.'],
    ['another range is still read', { max: 3 }, ' From 0 to 3.'],
  ])('%s', (_what, given, read) => {
    const text = 'Choose how many cards to draw, from 0 to 2.'
    expect(mount({ text, ...given }).text()).toBe(`${sourceName}: ${text}${read}`)
  })
})

describe('stepping and typing', () => {
  it.each<[string, Partial<NumberOptions>, string[], string]>([
    ['up twice', {}, ['More', 'More'], '2'],
    ['up over a left-out number', { except: [1] }, ['More'], '2'],
    ['down again', {}, ['More', 'More', 'Less'], '1'],
    ['not past the top', { max: 1 }, ['More', 'More'], '1'],
  ])('%s', async (_what, given, clicks, value) => {
    const { field, user } = mount(given)
    for (const name of clicks) {
      const button = screen.getByRole('button', { name })
      if (button.hasAttribute('disabled')) continue
      await user.click(button)
    }
    expect(field().value).toBe(value)
  })

  it('steps with the arrow keys over a left-out number', async () => {
    const { field, user } = mount({ except: [1, 2] })
    await user.keyboard('{ArrowUp}')
    expect(field().value).toBe('3')
    await user.keyboard('{ArrowDown}')
    expect(field().value).toBe('0')
  })

  it('moves with the slider, which is left out without a limit', () => {
    mount({ except: [3] })
    const slider = screen.getByRole('slider', { name: `${X} (slider)` })
    act(() => {
      fireEvent.change(slider, { target: { value: '3' } })
    })
    expect((screen.getByRole('spinbutton') as HTMLInputElement).value).toBe('4')
  })

  it('has no slider without a limit', () => {
    mount({ max: null })
    expect(screen.queryByRole('slider')).toBeNull()
  })
})

describe('answers', () => {
  it.each<[string, Partial<NumberOptions>, string, string | undefined]>([
    ['a number in range', {}, '3', undefined],
    ['above the top', {}, '6', 'Choose 5 or less.'],
    ['a left-out number', { except: [2] }, '2', '2 is not allowed here.'],
    ['nothing typed', {}, '', 'Enter a whole number.'],
  ])('typed: %s', async (_what, given, typed, problem) => {
    const { field, confirm, user, answer } = mount(given)
    await user.clear(field())
    if (typed !== '') await user.type(field(), typed)
    if (problem === undefined) {
      expect(confirm()).toBeEnabled()
      await user.keyboard('{Enter}')
      expect(answer.mock.calls).toEqual([[{ ChooseNumber: { Number: Number(typed) } }]])
    } else {
      expect(confirm()).toBeDisabled()
      expect(field()).toHaveAccessibleDescription(problem)
      await user.keyboard('{Enter}')
      expect(answer).not.toHaveBeenCalled()
    }
  })

  it('confirms by the button, once', async () => {
    const { confirm, user, answer } = mount()
    await user.click(screen.getByRole('button', { name: 'More' }))
    await user.click(confirm())
    expect(answer.mock.calls).toEqual([[{ ChooseNumber: { Number: 1 } }]])
  })

  it.each([
    [true, 1],
    [false, 0],
  ])('offers Undo only when the options allow it (%s)', async (canCancel, buttons) => {
    const { user, answer } = mount({ can_cancel: canCancel })
    const cancel = screen.queryAllByRole('button', { name: /^Cancel the (spell|ability)$/ })
    expect(cancel).toHaveLength(buttons)
    if (canCancel) {
      await user.click(must(cancel[0]))
      expect(answer.mock.calls).toEqual([['Undo']])
    }
  })
})

describe('the total cost of an X', () => {
  it.each<[string, number, string[], string]>([
    ['{R}', 1, [], 'Total cost: red'],
    ['{R}', 1, ['More', 'More', 'More'], 'Total cost: 3 generic, red'],
    ['{1}{G}', 2, ['More'], 'Total cost: 3 generic, green'],
  ])('%s with %i per X after %j reads "%s"', async (at, perX, clicks, label) => {
    const { user, container } = mount({ cost: cost(at), per_x: perX })
    for (const name of clicks) await user.click(screen.getByRole('button', { name }))
    const total = must(container.querySelector('[data-slot="number-total"] [role="img"]'))
    expect(total.getAttribute('aria-label')).toBe(label)
  })

  it('shows no total for a number that is not an X of a mana cost', () => {
    const { container } = mount()
    expect(container.querySelector('[data-slot="number-total"]')).toBeNull()
  })
})

describe('an X still to come', () => {
  const kicks = {
    min: 0,
    max: 4,
    text: 'Choose how many times to pay Multikicker {1}.',
    can_cancel: true,
    x_left: [4, 3, 2, 1, 0],
  }

  it('each number says what it leaves for X', () => {
    mount(kicks)
    const names = screen.getAllByRole('button').map((button) => button.getAttribute('aria-label'))
    expect(names).toEqual(
      expect.arrayContaining([
        'Not at all, X up to 4',
        'Once, X up to 3',
        '2 times, X up to 2',
        '3 times, X up to 1',
        '4 times, X is 0',
      ]),
    )
    expect(screen.getByRole('button', { name: '4 times, X is 0' })).toHaveTextContent('4X is 0')
  })

  it('a field says it for the number typed', async () => {
    const { user, field } = mount({ ...kicks, max: 20, x_left: Array.from({ length: 21 }, (_, n) => 20 - n) })
    await user.keyboard('20')
    expect(field()).toHaveValue(20)
    expect(screen.getByText('X is 0')).toBeInTheDocument()
  })

  it('an X held at 0 is shown with one way on and one back', async () => {
    const { answer, user } = mount({ max: 0, text: 'X is 0: no mana is left for it.', can_cancel: true })
    expect(screen.getByText(/no mana is left for it/)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Go on with X = 0' }))
    expect(answer).toHaveBeenCalledExactlyOnceWith({ ChooseNumber: { Number: 0 } })
  })
})

describe('a wide range of an announcement', () => {
  const wide = { max: 20, can_cancel: true }
  const row = (): string[] =>
    [...document.querySelectorAll('[data-slot="number-buttons"] button')].map((button) => button.textContent)
  const upTo = (last: number): string[] => Array.from({ length: last + 1 }, (_, n) => String(n))

  it.each<[string, Partial<NumberOptions>, string[]]>([
    ['twelve numbers all stand', { max: 11 }, upTo(11)],
    ['thirteen', { max: 12 }, [...upTo(10), '11+']],
    ['a life total', { max: 40 }, [...upTo(10), '11+']],
    ['no limit', { max: null }, [...upTo(10), '11+']],
    ['from 1, one left out', { min: 1, max: 30, except: [2] }, ['1', ...upTo(11).slice(3), '12+']],
  ])('%s', (_what, given, expected) => {
    mount({ ...wide, ...given })
    expect(row()).toEqual(expected)
  })

  it('a press on a number answers', async () => {
    const { user, answer } = mount(wide)
    await user.click(screen.getByRole('button', { name: '3' }))
    expect(answer.mock.calls).toEqual([[{ ChooseNumber: { Number: 3 } }]])
  })

  it('the last button opens the field at the first number beyond the row', async () => {
    const { user, answer, field, confirm } = mount(wide)
    await user.click(screen.getByRole('button', { name: '11 or more' }))
    expect(field()).toHaveValue(11)
    expect(field()).toHaveFocus()
    await user.click(screen.getByRole('button', { name: 'More' }))
    await user.click(confirm())
    expect(answer.mock.calls).toEqual([[{ ChooseNumber: { Number: 12 } }]])
  })

  it.each([
    ['3', 3],
    ['17', 17],
  ])(
    '%s typed is confirmed with Enter, for a first digit may not be the whole number',
    async (typed, number) => {
      const { user, answer } = mount(wide)
      await user.keyboard(typed)
      expect(answer).not.toHaveBeenCalled()
      await user.keyboard('{Enter}')
      expect(answer.mock.calls).toEqual([[{ ChooseNumber: { Number: number } }]])
    },
  )

  it('a number that cannot be taken back keeps the field', () => {
    const { field } = mount({ max: 20 })
    expect(field()).toBeInTheDocument()
  })
})
