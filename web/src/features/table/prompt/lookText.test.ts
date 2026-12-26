/** Goal: a choice of cards is a scry or surveil split only for library cards asked in the engine's words with 0 to all of them allowed, the split keeps the order looked at for 0, 1, 2, 3 and 5 cards, and the words of the split and of the order (piles, keys, which end of the library) are exact. */
import { describe, expect, it } from 'vitest'
import type { Zone } from '@/protocol/generated'
import { awayOf, awayPile, lookKeys, pileHeading, pileOf, splitLooked } from './lookText'

const SCRY = 'Put any number of the cards on the bottom of your library.'
const SURVEIL = 'Put any number of the cards into your graveyard.'
const library: Zone = { Library: 0 }
const hand: Zone = { Hand: 0 }
const zones = (count: number, zone: Zone = library): Zone[] => Array.from({ length: count }, () => zone)

describe('awayOf', () => {
  it.each([
    ['a scry of 4', { min: 0, max: 4, text: SCRY }, zones(4), 'bottom'],
    ['a scry of 1 (the mulligan scry)', { min: 0, max: 1, text: SCRY }, zones(1), 'bottom'],
    ['a surveil of 3', { min: 0, max: 3, text: SURVEIL }, zones(3), 'graveyard'],
    ['a scry whose max is above the cards on offer', { min: 0, max: 9, text: SCRY }, zones(2), 'bottom'],
    [
      'a search of the library',
      { min: 0, max: 2, text: 'Search your library for up to two cards.' },
      zones(5),
      null,
    ],
    ['a scry that must choose one', { min: 1, max: 4, text: SCRY }, zones(4), null],
    ['a scry that may not take all', { min: 0, max: 3, text: SCRY }, zones(4), null],
    ['cards of a hand in the same words', { min: 0, max: 2, text: SCRY }, zones(2, hand), null],
    ['a card the view does not hold', { min: 0, max: 2, text: SCRY }, [library, undefined], null],
    ['no words', { min: 0, max: 2 }, zones(2), null],
    ['nothing on offer', { min: 0, max: 0, text: SCRY }, [], null],
  ])('reads %s', (_what, question, where, expected) => {
    expect(awayOf(question, where.length, where)).toBe(expected)
  })

  it('needs one zone for each card on offer', () => {
    expect(awayOf({ min: 0, max: 3, text: SCRY }, 3, zones(2))).toBeNull()
  })
})

describe('splitLooked', () => {
  const looked = [10, 11, 12, 13, 14]
  it.each([
    [0, [], []],
    [1, [], [10]],
    [2, [11], [10]],
    [3, [10, 11, 12], []],
    [5, [14, 10, 12], [11, 13]],
  ])('of %i cards sends %j away in the order looked at', (count, away, top) => {
    const cards = looked.slice(0, count)
    const split = splitLooked(cards, new Set(away))
    expect(split.away).toEqual(cards.filter((id) => away.includes(id)))
    expect(split.top).toEqual(top)
    expect([...split.top, ...split.away].toSorted((a, b) => a - b)).toEqual(cards)
  })
})

describe('the words', () => {
  it.each([
    ['bottom', 'on the bottom'],
    ['graveyard', 'in the graveyard'],
  ] as const)('name the away pile of a %s split "%s"', (kind, pile) => {
    expect(awayPile(kind)).toBe(pile)
  })

  it.each([
    [1, 'Press 1 to move the card, then Confirm.'],
    [4, 'Press 1 to 4 to send that card to the other pile, the top card being 1.'],
    [12, 'Press 1 to 9, or 0, to send that card to the other pile, the top card being 1.'],
  ])('tell the keys for %i cards', (count, keys) => {
    expect(lookKeys(count)).toBe(keys)
  })
})

describe('the order of the cards put back', () => {
  it.each([
    ['Put the cards on top of your library in any order.', 'top'],
    ['Put the cards on the bottom of your library in any order.', 'bottom'],
    ['Order.', 'top'],
    ['', 'top'],
  ] as const)('reads "%s" as going to the %s', (words, pile) => {
    expect(pileOf(words)).toBe(pile)
  })

  it('heads each end', () => {
    expect(pileHeading('top')).toBe('Top of your library')
    expect(pileHeading('bottom')).toBe('Bottom of your library')
  })
})
