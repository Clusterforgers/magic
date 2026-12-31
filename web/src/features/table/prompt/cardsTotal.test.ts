// Goal: a choice of cards under a total closes the cards that would pass it, counts a negative power down, and words the total so far; an exact total fits only the sets that make it and says so; one that lets nothing be chosen instead ("exactly two cards", "four or more card types among them") fits no card at all and the whole sets, and nothing between.
import { describe, expect, it } from 'vitest'
import type { CardsTotal } from '@/protocol/generated'
import { cardsTotalWords, chosenSum, fitsCardsTotal, overTotal } from './cardsTotal'

const from = [1, 2, 3, 4]
const total: CardsTotal = { most: 4, values: [3, 2, 1, -1], stat: 'power' }
const pair: CardsTotal = { most: 2, exact: true, or_none: true, values: [1, 1, 1, 1], stat: 'cards' }
// An artifact creature, a land, an enchantment and a creature.
const types: CardsTotal = {
  most: 4,
  least: true,
  or_none: true,
  values: [],
  kinds: [3, 4, 8, 2],
  stat: 'card types',
}
const power: CardsTotal = { most: 5, least: true, or_none: true, values: [3, 2, 1, -1], stat: 'power' }
const exact: CardsTotal = { most: 3, exact: true, values: [3, 2, 1, 0], stat: 'mana value' }

describe('cards under a total', () => {
  it.each([
    [[], [], 0],
    [[1], [2], 3],
    [[1, 4], [], 2],
    [[2, 3], [1], 3],
  ])('chosen %j closes %j and sums %i', (chosen, shut, sum) => {
    expect([...overTotal(from, total, chosen)]).toEqual(shut)
    expect(chosenSum(from, total, chosen)).toBe(sum)
  })

  it('fits only within the most, and anything without a total', () => {
    expect(fitsCardsTotal(from, total, [1, 3])).toBe(true)
    expect(fitsCardsTotal(from, total, [1, 2])).toBe(false)
    expect(fitsCardsTotal(from, undefined, [1, 2])).toBe(true)
    expect(overTotal(from, undefined, []).size).toBe(0)
  })

  it('words the total so far', () => {
    expect(cardsTotalWords(from, total, [1])).toBe('Total power 3 of at most 4.')
    expect(cardsTotalWords(from, null, [1])).toBe('')
  })

  it.each([
    [[1], true],
    [[2, 3], true],
    [[1, 4], true],
    [[2], false],
    [[], false],
    [[4], false],
  ])('an exact total fits %j: %s', (chosen, fits) => {
    expect(fitsCardsTotal(from, exact, chosen)).toBe(fits)
  })

  it.each([
    ['exactly two', pair, [], true, [], 'Cards 0 of exactly 2, or choose none.'],
    ['exactly two', pair, [3], false, [], 'Cards 1 of exactly 2, or choose none.'],
    ['exactly two', pair, [3, 1], true, [2, 4], 'Cards 2 of exactly 2, or choose none.'],
    ['four card types', types, [], true, [], 'Card types 0 of at least 4, or choose none.'],
    ['four card types', types, [1, 2], false, [], 'Card types 3 of at least 4, or choose none.'],
    ['four card types', types, [1, 4, 2], false, [], 'Card types 3 of at least 4, or choose none.'],
    ['four card types', types, [1, 2, 3], true, [], 'Card types 4 of at least 4, or choose none.'],
    ['total power 5', power, [], true, [], 'Total power 0 of at least 5, or choose none.'],
    ['total power 5', power, [1, 2, 4], false, [], 'Total power 4 of at least 5, or choose none.'],
    ['total power 5', power, [1, 2, 3], true, [], 'Total power 6 of at least 5, or choose none.'],
  ])('%s or none', (_what, asked, chosen, fits, shut, words) => {
    expect(fitsCardsTotal(from, asked, chosen)).toBe(fits)
    expect([...overTotal(from, asked, chosen)]).toEqual(shut)
    expect(cardsTotalWords(from, asked, chosen)).toBe(words)
  })

  it('closes what would pass an exact total and words it', () => {
    expect([...overTotal(from, exact, [2])]).toEqual([1])
    expect(cardsTotalWords(from, exact, [2])).toBe('Total mana value 2 of exactly 3.')
  })
})
