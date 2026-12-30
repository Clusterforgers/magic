/** Goal: the optional costs of a spell are cut into words and mana symbols as the card prints them, the lines that take or leave one name the whole cost where the server says it, their extra cost adds the mana of the chosen ones and lists the parts that are not mana, a second gift is refused with a reason, the answer lists the chosen costs in ascending order, and a line says what its costs leave for an X still to come. */
import { describe, expect, it } from 'vitest'
import type { CostsOptions, OptionalCost } from '@/protocol/generated'
import { cost } from '@/test-utils/mana'
import {
  confirmCosts,
  costKeysWords,
  costsAnswer,
  costsSentence,
  isSplice,
  extraCost,
  extraCostWords,
  labelPieces,
  parseSymbol,
  refusal,
  SEAT_BASE,
  tooMuch,
  wholeCost,
  withCostLine,
  withoutCostLine,
  withXLeft,
} from './costsText'

describe('labelPieces', () => {
  // A symbol is shown in angle brackets, words as they are.
  it.each<[string, string]>([
    ['Kicker {2}{R}', 'Kicker <2><R>'],
    ['Buyback {3}', 'Buyback <3>'],
    ['Entwine {C}', 'Entwine <C>'],
    ['Kicker {W/U}', 'Kicker {W/U}'],
    ['Gift to player 2', 'Gift to player 2'],
    ['Kicker {1}{G}, Discard a card', 'Kicker <1><G>, Discard a card'],
  ])('cuts "%s" into "%s"', (label, shown) => {
    const text = labelPieces(label)
      .map((piece) => ('symbol' in piece ? `<${piece.inner}>` : piece.text))
      .join('')
    expect(text).toBe(shown)
  })

  it.each([
    ['2', { Generic: 2 }],
    ['G', { Colored: 'Green' }],
    ['C', 'Colorless'],
    ['W/U', null],
    ['X', null],
  ])('reads the symbol {%s}', (inner, symbol) => {
    expect(parseSymbol(inner)).toEqual(symbol)
  })
})

describe('extraCost', () => {
  it.each<[string, string[], string, string[]]>([
    ['nothing chosen', [], '', []],
    ['one kicker', ['Kicker {2}{R}'], '{2}{R}', []],
    ['two kickers add up', ['Kicker {1}{G}', 'Buyback {3}'], '{4}{G}', []],
    ['colours in card order', ['Kicker {G}{W}', 'Kicker {R}{W}'], '{W}{W}{R}{G}', []],
    ['a gift is not mana', ['Gift to player 2'], '', ['Gift to player 2']],
    ['a part after the mana', ['Kicker {1}{G}, Discard a card'], '{1}{G}', ['Discard a card']],
    ['colourless', ['Kicker {C}{C}'], '{C}{C}', []],
  ])('%s', (_what, labels, mana, others) => {
    const extra = extraCost(labels)
    expect(extra.mana).toEqual(mana === '' ? [] : cost(mana))
    expect(extra.others).toEqual(others)
  })

  it.each<[string[], string]>([
    [[], 'nothing'],
    [['Kicker {2}{R}'], '{2}{R}'],
    [['Kicker {2}{R}', 'Gift to player 2'], '{2}{R} and Gift to player 2'],
    [['Gift to player 2'], 'Gift to player 2'],
  ])('says %j as "%s"', (labels, words) => {
    expect(extraCostWords(extraCost(labels))).toBe(words)
  })
})

describe('refusal', () => {
  const kicker: OptionalCost = { index: 0, label: 'Kicker {2}{R}' }
  const giftA: OptionalCost = { index: SEAT_BASE + 1, label: 'Gift to player 2' }
  const giftB: OptionalCost = { index: SEAT_BASE + 2, label: 'Gift to player 3' }
  const all = [kicker, giftA, giftB]

  it.each<[string, OptionalCost, number[], string | undefined]>([
    ['a kicker with nothing chosen', kicker, [], undefined],
    ['a kicker beside a gift', kicker, [giftA.index], undefined],
    ['a first gift', giftA, [], undefined],
    ['a gift beside a kicker', giftA, [0], undefined],
    ['the same gift again, to take it back', giftA, [giftA.index], undefined],
    [
      'a second gift',
      giftB,
      [giftA.index],
      'Only one gift can be promised: take back "Gift to player 2" to choose "Gift to player 3".',
    ],
  ])('%s', (_what, toggled, chosen, reason) => {
    expect(refusal(toggled, chosen, all)).toBe(reason)
  })
})

describe('tooMuch', () => {
  const totals = (unpaid: boolean): CostsOptions => ({
    source: 1,
    optional: [0, 1, 2, 3].map((index) => ({ index, label: `Kicker {${index}}` })),
    totals: [
      { costs: [], mana: cost('{2}{U}') },
      { costs: [0], mana: cost('{2}{W}{U}') },
      { costs: [0, 1], mana: cost('{4}{W}{U}{B}'), ...(unpaid ? { unpaid } : {}) },
      { costs: [0, 1, 2], mana: cost('{6}{W}{U}{B}'), unpaid: true },
    ],
  })
  it.each<[string, boolean, number[], string | undefined]>([
    ['nothing chosen', true, [], undefined],
    ['one that can be paid', true, [0], undefined],
    ['two that can be paid together', false, [0, 1], undefined],
    ['two that cannot', true, [0, 1], 'You cannot pay for both: {4}{W}{U}{B} in all. Take one back.'],
    [
      'the same two the other way round',
      true,
      [1, 0],
      'You cannot pay for both: {4}{W}{U}{B} in all. Take one back.',
    ],
    ['three', true, [2, 0, 1], 'You cannot pay for all 3: {6}{W}{U}{B} in all. Take one back.'],
    ['a set the server says nothing of', true, [1, 2], undefined],
    [
      'a set it does not tell that holds one it does',
      true,
      [0, 1, 3],
      'You cannot pay for Kicker {0} and Kicker {1} together: {4}{W}{U}{B} in all. Take one back.',
    ],
  ])('%s', (_what, unpaid, chosen, words) => {
    expect(tooMuch(totals(unpaid), chosen)).toBe(words)
  })
})

describe('the words and the answer', () => {
  it.each<[number, string]>([
    [0, 'Burst Lightning: choose the optional costs to pay, or none.'],
    [1, 'Burst Lightning: 1 optional cost chosen. Confirm, or change the choice.'],
    [3, 'Burst Lightning: 3 optional costs chosen. Confirm, or change the choice.'],
  ])('says %i chosen', (chosen, sentence) => {
    expect(costsSentence('Burst Lightning', chosen)).toBe(sentence)
  })

  it.each<[number, string]>([
    [0, 'Glacial Ray: choose the cards to reveal and splice onto it, or none.'],
    [1, 'Glacial Ray: 1 card to splice. Confirm, or change the choice.'],
    [2, 'Glacial Ray: 2 cards to splice. Confirm, or change the choice.'],
  ])('says %i spliced', (chosen, sentence) => {
    expect(costsSentence('Glacial Ray', chosen, true)).toBe(sentence)
  })

  it.each<[string[], boolean]>([
    [['Splice Glacial Ray {1}{R}'], true],
    [['Splice Glacial Ray {1}{R}', 'Splice Torrent of Stone {4}{R}'], true],
    [['Kicker {2}'], false],
    [[], false],
  ])('%j are cards to splice: %s', (labels, splice) => {
    expect(isSplice(labels.map((label, index) => ({ index, label })))).toBe(splice)
  })

  it.each<[number, string]>([
    [1, 'Press 1 to take the cost or leave it.'],
    [3, 'Press 1 to 3 to take a cost or leave it.'],
    [12, 'Press 1 to 9, or 0, to take one of the first ten costs or leave it.'],
  ])('names the keys for %i costs', (count, words) => {
    expect(costKeysWords(count)).toBe(words)
  })

  it('lists the chosen costs in ascending order', () => {
    expect(costsAnswer([SEAT_BASE + 1, 1, 0])).toEqual([0, 1, SEAT_BASE + 1])
    expect(costsAnswer([])).toEqual([])
  })
})

describe('the whole cost', () => {
  const options: CostsOptions = {
    source: 1,
    optional: [
      { index: 0, label: 'Kicker {5}' },
      { index: 2, label: 'Buyback {3}' },
    ],
    totals: [
      { costs: [], mana: cost('{2}{U}{U}') },
      { costs: [0], mana: cost('{7}{U}{U}') },
      { costs: [0, 2], mana: cost('{10}{U}{U}') },
    ],
  }

  it.each<[number[], string | undefined]>([
    [[], '{2}{U}{U}'],
    [[0], '{7}{U}{U}'],
    [[2, 0], '{10}{U}{U}'],
    [[2], undefined],
  ])('finds the total of %j', (chosen, mana) => {
    expect(wholeCost(options, chosen)).toEqual(mana === undefined ? undefined : cost(mana))
  })

  it.each<[string, string, string | undefined, string]>([
    ['a kicker', 'Kicker {5}', '{7}{U}{U}', 'With kicker {7}{U}{U}'],
    [
      'a second part',
      'Kicker {B}, Sacrifice a creature',
      '{1}{B}',
      'With kicker {1}{B}, Sacrifice a creature',
    ],
    ['a cost without mana', 'Gift to player 2', '{1}{B}', 'Gift to player 2, {1}{B} in all'],
    ['no total', 'Kicker {5}', undefined, 'Kicker {5}'],
  ])('takes %s', (_what, label, mana, line) => {
    expect(withCostLine({ index: 0, label }, mana === undefined ? undefined : cost(mana))).toBe(line)
  })

  it.each<[string, string, string | undefined, string]>([
    ['a kicker', 'Kicker {5}', '{2}{U}{U}', 'Without kicker {2}{U}{U}'],
    ['a cost without mana', 'Gift to player 2', '{1}{B}', 'No extra cost {1}{B}'],
    ['no total', 'Kicker {5}', undefined, 'No extra cost'],
  ])('leaves %s', (_what, label, mana, line) => {
    expect(withoutCostLine({ index: 0, label }, mana === undefined ? undefined : cost(mana))).toBe(line)
  })
})

describe('the button that sends the costs', () => {
  const kicker: OptionalCost = { index: 0, label: 'Kicker {2}{R}' }
  const buyback: OptionalCost = { index: 1, label: 'Buyback {3}' }
  const sacrifice: OptionalCost = { index: 0, label: 'Sacrifice an artifact' }
  const splice: OptionalCost = { index: 0, label: 'Splice Glacial Ray {1}{R}' }
  const gifts: OptionalCost[] = [
    { index: SEAT_BASE + 1, label: 'Gift a card to Bo' },
    { index: SEAT_BASE + 2, label: 'Gift a card to Cy' },
  ]
  const short = { ...kicker, why: 'OtherCost' } as const
  it.each<[string, Pick<CostsOptions, 'optional' | 'barred'>, number[], string]>([
    ['one left', { optional: [kicker] }, [], 'Cast without kicker'],
    ['one taken', { optional: [kicker] }, [0], 'Cast with kicker'],
    ['one that cannot be paid', { optional: [], barred: [short] }, [], 'Cast without kicker'],
    ['one without mana', { optional: [sacrifice] }, [0], 'Cast with the extra cost'],
    ['none of two', { optional: [buyback], barred: [short] }, [], 'Cast without extras'],
    ['one of two', { optional: [kicker, buyback] }, [1], 'Cast with buyback'],
    ['both', { optional: [kicker, buyback] }, [0, 1], 'Cast with 2 extras'],
    ['no gift', { optional: gifts }, [], 'Cast without a gift'],
    ['a gift', { optional: gifts }, [SEAT_BASE + 2], 'Cast with a gift to Cy'],
    ['no splice', { optional: [splice] }, [], 'Cast without splicing'],
    ['a splice', { optional: [splice] }, [0], 'Cast with 1 spliced card'],
  ])('%s', (_what, costs, chosen, words) => {
    expect(confirmCosts({ source: 1, ...costs }, chosen)).toBe(words)
  })
})

describe('an X still to come', () => {
  const options = {
    source: 1,
    optional: [
      { index: 0, label: 'Kicker {2}{R}' },
      { index: 1, label: 'Buyback {3}' },
    ],
    x_left: [
      { costs: [], x: 6 },
      { costs: [0], x: 3 },
      { costs: [0, 1], x: 0 },
    ],
  }

  it.each<[number[], string]>([
    [[], 'It, X up to 6'],
    [[0], 'It, X up to 3'],
    [[1, 0], 'It, X is 0'],
    [[1], 'It'],
  ])('the costs %j leave it', (chosen, line) => {
    expect(withXLeft('It', options, chosen)).toBe(line)
  })
})
