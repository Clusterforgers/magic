/** Goal: for one permanent with two kinds, three and ten permanents, the RemoveCounters prompt has the same form: a row for each kind on each permanent with what it holds, everything at none, focus on the first number, Confirm off until the total is reached, buttons, typing, arrow keys and presses on the cards agreeing, one answer with a number for each row, and Undo only where the cost can be taken back. */
import { fireEvent, screen, within } from '@testing-library/react'
import { beforeAll, describe, expect, it } from 'vitest'
import type { CountersOn, CountersOptions } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'
import { preloadRarePrompts } from './rarePrompts'

beforeAll(preloadRarePrompts)

const fixture = fixtureOf(2)
const own = creaturesOf(fixture, 0)
const source = must(own[0])
const TEXT = 'Remove 3 counters from among creatures you control.'
const row = (on: number, count: number, counter: CountersOn['counter'] = '+1/+1'): CountersOn => ({
  on,
  counter,
  count,
})
const TWO = [row(source, 3), row(must(own[1]), 2)]
const KINDS = [row(source, 2), row(source, 2, { Other: 'shield' })]
const TEN = Array.from({ length: 10 }, (_, at) => row(at < own.length ? must(own[at]) : 9000 + at, 1))

function mount(from: CountersOn[], given: Partial<CountersOptions> = {}) {
  const options: CountersOptions = { source, total: 3, from, text: TEXT, ...given }
  const table = renderDecision({ RemoveCounters: options })
  const root = table.container
  const rows = (): HTMLElement[] => [...root.querySelectorAll<HTMLElement>('[data-slot="divide-row"]')]
  const fields = (): HTMLInputElement[] => screen.getAllByRole('spinbutton') as HTMLInputElement[]
  const taken = (): number[] => fields().map((field) => Number(field.value))
  const confirm = (): HTMLElement => must(root.querySelector<HTMLElement>('[data-slot="remove-confirm"]'))
  const status = (): string => must(root.querySelector('[data-slot="remove-status"]')).textContent ?? ''
  const press = (name: 'Less' | 'More' | 'Max', at: number): void => {
    fireEvent.click(within(must(rows()[at])).getByRole('button', { name: new RegExp(`^${name} `) }))
  }
  return { ...table, rows, fields, taken, confirm, status, press }
}

describe('the form', () => {
  it.each<[string, CountersOn[]]>([
    ['two kinds on one permanent', KINDS],
    ['two permanents', TWO],
    ['ten permanents', TEN],
  ])('%s: a row each, nothing chosen, Confirm off', (_what, from) => {
    const { rows, taken, confirm, status, fields } = mount(from)
    expect(rows()).toHaveLength(from.length)
    expect(taken()).toEqual(from.map(() => 0))
    expect(confirm()).toBeDisabled()
    expect(status()).toBe('3 more to choose.')
    expect(fields()[0]).toHaveFocus()
    expect(new Set(fields().map((field) => field.getAttribute('aria-label'))).size).toBe(from.length)
  })

  it.each<[string, (table: ReturnType<typeof mount>) => void, number[]]>([
    ['More', ({ press }) => [0, 0, 1].forEach((at) => press('More', at)), [2, 1]],
    ['Max', ({ press }) => press('Max', 0), [3, 0]],
    [
      'Max, then one to the other',
      ({ press }) => {
        press('Max', 0)
        press('More', 1)
      },
      [2, 1],
    ],
    [
      'typing',
      ({ fields }) => {
        fireEvent.change(must(fields()[1]), { target: { value: '9' } })
        fireEvent.change(must(fields()[0]), { target: { value: '1' } })
      },
      [1, 2],
    ],
    [
      'arrow keys',
      ({ fields }) => {
        const field = must(fields()[0])
        for (let n = 0; n < 3; n += 1) fireEvent.keyDown(field, { key: 'ArrowUp' })
      },
      [3, 0],
    ],
    ['End', ({ fields }) => fireEvent.keyDown(must(fields()[0]), { key: 'End' }), [3, 0]],
  ])('%s chooses, and Confirm sends one number for each row', (_what, act, expected) => {
    const table = mount(TWO)
    act(table)
    expect(table.taken()).toEqual(expected)
    expect(table.confirm()).toBeEnabled()
    fireEvent.click(table.confirm())
    expect(table.answer.mock.calls).toEqual([[{ RemoveCounters: { Removed: expected } }]])
  })

  it.each([true, false])('Undo stands where the cost can be taken back: %s', (can_cancel) => {
    mount(TWO, { can_cancel })
    expect(screen.queryByRole('button', { name: /Undo|Cancel/ }) !== null).toBe(can_cancel)
  })

  it('a press on a card is its plus button, stands on the card and says what it moved', () => {
    const table = mount(TWO)
    const card = (at: number): HTMLElement =>
      must(table.container.querySelector<HTMLElement>(`button[data-object-id="${must(TWO[at]).on}"]`))
    for (const at of [0, 0, 1]) fireEvent.click(card(at))
    expect(table.taken()).toEqual([2, 1])
    fireEvent.click(card(1))
    expect(table.taken()).toEqual([1, 2])
    expect(table.status()).toMatch(/^1 moved from .+\.$/)
    expect(card(1).textContent).toContain('−2')
  })

  it('walks a row at a time with Tab', async () => {
    const { user, fields } = mount(TWO)
    await user.tab()
    expect(fields()[1]).toHaveFocus()
  })
})
