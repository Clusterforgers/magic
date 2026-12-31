// Goal: a new game starts as Commander and its house rules open with the rules that format plays by, which they change; the free mulligan follows the seats until a player sets it.
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { formatRuleWords } from '@/lib/houseRules'
import { openCreateForm, typeSeats } from '@/test-utils/createForm'

describe('the rules of a format, named', () => {
  it.each([
    [2, []],
    [4, ['1 free mulligan']],
  ])('lists what Commander plays by at %i seats that the house rules can change', (seats, free) => {
    expect(formatRuleWords('commander', seats)).toEqual([
      'Starting life 40',
      ...free,
      'Commander tax 2',
      'Commander damage 21',
      'Singleton decks',
      'Color identity enforced',
      'Decks of 100 cards',
    ])
  })
})

describe('the form', () => {
  it('says which rules a Commander game plays by, and drops the line for Normal', async () => {
    const { user } = await openCreateForm({}, 'default')
    expect(screen.getByRole('radio', { name: /^Commander/ })).toBeChecked()
    const line = document.querySelector('[data-slot="format-rules"]')
    expect(line).toHaveTextContent(
      'Commander rules: Starting life 40 · 1 free mulligan · Commander tax 2 · Commander damage 21 · Singleton decks · Color identity enforced · Decks of 100 cards',
    )
    expect(line?.closest('details')).toHaveAttribute('data-slot', 'house-rules')
    await user.click(screen.getByRole('radio', { name: /^Normal/ }))
    expect(document.querySelector('[data-slot="format-rules"]')).toBeNull()
  })

  it('shows the free mulligans of the table’s size and keeps what a player set', async () => {
    const { user } = await openCreateForm({}, 'default')
    await user.click(screen.getByText('House rules'))
    const field = screen.getByLabelText('Free mulligans')
    const line = document.querySelector('[data-slot="format-rules"]')
    for (const [seats, free] of [
      [2, 0],
      [3, 1],
      [2, 0],
      [4, 1],
    ] as const) {
      await typeSeats(user, seats)
      expect(field).toHaveAttribute('placeholder', String(free))
      expect(line?.textContent.includes('1 free mulligan')).toBe(free === 1)
    }
    await user.type(field, '2')
    await typeSeats(user, 2)
    expect(field).toHaveValue('2')
    expect(document.querySelector('[data-slot="house-rules-summary"]')).toHaveTextContent('1 rule differs')
  })
})
