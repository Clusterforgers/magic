/** Goal: a choice of cards is split into trays only for library cards asked in the engine's scry or surveil words, or for its questions about two piles, with none to all of them allowed; the split keeps the order looked at, and the words of the trays, the keys and Confirm read right. */
import { describe, expect, it } from 'vitest'
import type { Zone } from '@/protocol/generated'
import {
  lookKeys,
  lookProgress,
  orderPreview,
  pileOf,
  SCRY_SPLIT,
  splitLooked,
  splitOf,
  splitTitle,
  SURVEIL_SPLIT,
} from './lookText'

const SCRY = 'Put any number of the cards on the bottom of your library.'
const SURVEIL = 'Put any number of the cards into your graveyard.'
const PILES = 'Separate the cards into two piles: choose the cards of the first pile.'
const library: Zone = { Library: 0 }
const hand: Zone = { Hand: 0 }
const zones = (count: number, zone: Zone = library): Zone[] => Array.from({ length: count }, () => zone)

describe('splitOf', () => {
  it.each([
    ['a scry of 4', { min: 0, max: 4, text: SCRY }, zones(4), 'On the bottom'],
    ['a scry of 1 (the mulligan scry)', { min: 0, max: 1, text: SCRY }, zones(1), 'On the bottom'],
    ['a surveil of 3', { min: 0, max: 3, text: SURVEIL }, zones(3), 'In the graveyard'],
    [
      'a scry whose max is above the cards on offer',
      { min: 0, max: 9, text: SCRY },
      zones(2),
      'On the bottom',
    ],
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
    ['two piles', { min: 0, max: 3, text: PILES }, zones(3, 'Battlefield'), 'Pile 1'],
    [
      'a pile face down and one face up',
      {
        min: 0,
        max: 2,
        text: 'Separate the cards into a face-down pile and a face-up pile: choose the cards of the face-down pile.',
      },
      zones(2, 'Exile'),
      'Face-down pile',
    ],
    [
      'a named pile',
      { min: 0, max: 2, text: 'Separate into 2 piles: choose the cards of the pile "Silver".' },
      zones(2, hand),
      'Silver',
    ],
    ['piles that must hold a card', { min: 1, max: 3, text: PILES }, zones(3), null],
    ['no words', { min: 0, max: 2 }, zones(2), null],
    ['nothing on offer', { min: 0, max: 0, text: SCRY }, [], null],
  ])('reads %s', (_what, question, where, expected) => {
    expect(splitOf(question, where.length, where)?.go ?? null).toBe(expected)
  })

  it('needs one zone for each card on offer', () => {
    expect(splitOf({ min: 0, max: 3, text: SCRY }, 3, zones(2))).toBeNull()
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
    [SCRY_SPLIT, 0, 4, 'Keep all 4 on top'],
    [SCRY_SPLIT, 2, 4, 'Put 2 on the bottom'],
    [SURVEIL_SPLIT, 3, 3, 'Put all 3 in the graveyard'],
  ])('of Confirm for %o with %i of %i away', (split, going, total, words) => {
    expect(split.confirm(going, total)).toBe(words)
  })

  it('title a split and tell where the cards are', () => {
    expect(splitTitle(SURVEIL_SPLIT, 3)).toBe('Choose which of the 3 cards go here: in the graveyard.')
    expect(lookProgress(2, 1, SCRY_SPLIT)).toBe('On top: 2 cards. On the bottom: 1 card.')
  })

  it.each([
    [1, 'Press 1 to send that card to the other tray and back.'],
    [4, 'Press 1 to 4 to send that card to the other tray and back.'],
    [12, 'Press 1 to 9, or 0, to send that card to the other tray and back.'],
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

  it('previews each end', () => {
    expect(orderPreview(['A', 'B', 'C'], 'top')).toBe('Top of your library: A, then B, then C.')
    expect(orderPreview(['A'], 'bottom')).toBe('Bottom of your library, top to bottom: A.')
  })
})
