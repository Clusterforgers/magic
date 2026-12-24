/** Goal: a mix of mana never passes the number to add and is sent as one answer for each mana; the choices about several cards are sent in the order of the cards, move on option by option and never hold more yeses than can be paid for; and the words name the count of each answer. */
import { describe, expect, it } from 'vitest'
import {
  aboutEach,
  allOf,
  eachAnswer,
  eachConfirm,
  eachFits,
  eachSentence,
  manaSentence,
  manaWords,
  mixAnswer,
  mixed,
  nextChoice,
  withMana,
} from './asOne'

describe('several mana', () => {
  it.each([
    [[0, 0], 0, 2, [2, 0]],
    [[2, 1], 1, 9, [2, 2]],
    [[2, 2], 0, 3, [2, 2]],
    [[2, 2], 0, -1, [0, 2]],
  ])('%j with option %d at %d of 4 is %j', (mix, index, wanted, expected) => {
    expect(withMana(mix, index, wanted, 4)).toEqual(expected)
  })

  it('answers once for each mana', () => {
    const one = (index: number) => ({ ChooseOption: index })
    expect(allOf(1, 3)).toEqual({ AsOne: [one(1), one(1), one(1)] })
    expect(mixAnswer([2, 0, 1])).toEqual({ AsOne: [one(0), one(0), one(2)] })
    expect(mixed([2, 0, 1])).toBe(3)
  })

  it('says how many are left', () => {
    expect(manaSentence('Ritual', 4, 0)).toBe('Ritual: Add 4 mana, all of one color or a mix.')
    expect(manaSentence('Ritual', 4, 3)).toBe('Ritual: 3 of 4 mana chosen. Choose 1 more.')
    expect(manaSentence('Ritual', 4, 4)).toBe('Ritual: All 4 mana chosen. Press Confirm, or change the mix.')
    expect([manaWords({ Color: 'Black' }), manaWords({ Label: '{C}' }), manaWords(undefined)]).toEqual([
      'black',
      '{C}',
      'mana',
    ])
  })
})

describe('several cards', () => {
  it('sends the choices in the order of the cards', () => {
    expect(eachAnswer([1, 0], true)).toEqual({ AsOne: [{ YesNo: true }, { YesNo: false }] })
    expect(eachAnswer([2, 0], false)).toEqual({ AsOne: [{ ChooseOption: 2 }, { ChooseOption: 0 }] })
  })

  it.each([
    [[0, 0], 0, 2, undefined, [1, 0]],
    [[1, 0], 0, 2, undefined, [0, 0]],
    [[1, 0], 1, 2, 1, [1, 0]],
    [[2, 0], 0, 3, undefined, [0, 0]],
  ])('%j moves card %d on among %d with at most %s paid: %j', (each, at, count, most_yes, expected) => {
    const asOne = { times: 2, ...(most_yes === undefined ? {} : { most_yes }) }
    expect(nextChoice(each, at, count, asOne)).toEqual(expected)
  })

  it('holds the yeses to what can be paid', () => {
    expect(eachFits([1, 1], { times: 2, most_yes: 1 })).toBe(false)
    expect(eachFits([1, 0], { times: 2, most_yes: 1 })).toBe(true)
    expect(eachFits([1, 1], { times: 2 })).toBe(true)
  })

  it.each([
    [[0, 0], 'No for all 2'],
    [[1, 0, 0], 'No for 2, Yes for 1'],
  ])('%j reads %s on the button', (each, expected) => {
    expect(eachConfirm(each, ['No', 'Yes'])).toBe(expected)
  })

  it('asks about each card, not about the first by name', () => {
    expect(aboutEach('Pay 4 life for Opt?', 'Opt')).toBe('Pay 4 life for it?')
    expect(aboutEach('Pay 4 life?', undefined)).toBe('Pay 4 life?')
    expect(eachSentence('Library', 'Pay 4 life?', [1, 2])).toBe('Library: For each of 2 cards: pay 4 life?')
  })
})
