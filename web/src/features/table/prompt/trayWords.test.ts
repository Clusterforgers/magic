/** Goal: the words of the trays are true for every split: Confirm says how many cards stay or go and where, the question names a single card, and a card's place counts from the top of the library. */
import { describe, expect, it } from 'vitest'
import { confirmTrays, placeCaption, trayQuestion } from './trayWords'

describe('confirmTrays', () => {
  it.each([
    [1, 0, 'bottom', 'Keep it on top'],
    [2, 0, 'bottom', 'Keep both on top'],
    [4, 0, 'graveyard', 'Keep all 4 on top'],
    [0, 1, 'bottom', 'Put it on the bottom'],
    [0, 2, 'graveyard', 'Put both in the graveyard'],
    [0, 3, 'bottom', 'Put all 3 on the bottom'],
    [1, 1, 'graveyard', 'Put 1 in the graveyard'],
    [1, 3, 'bottom', 'Put 3 on the bottom'],
  ] as const)('with %i kept and %i sent to the %s says "%s"', (top, away, to, words) => {
    expect(confirmTrays(top, away, to)).toBe(words)
  })
})

describe('trayQuestion', () => {
  it.each([
    [['Island'], 'bottom', 'Keep Island on top, or put it on the bottom?'],
    [['Island'], 'graveyard', 'Keep Island on top, or put it in the graveyard?'],
    [['Island', 'Opt'], 'bottom', 'Which cards go to the bottom?'],
    [['Island', 'Opt', 'Ponder'], 'graveyard', 'Which cards go to the graveyard?'],
  ] as const)('for %j asks about the %s', (names, to, words) => {
    expect(trayQuestion(names, to)).toBe(words)
  })
})

describe('placeCaption', () => {
  it.each([
    [0, 1, true, 'Drawn next'],
    [0, 3, true, 'Drawn next'],
    [1, 3, true, '2nd'],
    [3, 5, true, '4th'],
    [0, 1, false, ''],
    [0, 2, false, '1st'],
    [2, 3, false, '3rd'],
  ] as const)('of place %i among %i (top: %s) is "%s"', (place, count, top, words) => {
    expect(placeCaption(place, count, top)).toBe(words)
  })
})
