/** Goal: the split of a DivideAmount prompt starts at the server's even division, keeps every share from one to what the others leave, is legal exactly when the shares add up to the total, and is sent in the order of the targets; tokens that enter attacking are shared the same way with targets that may get none, one more taking a token from the fullest target. */
import { describe, expect, it } from 'vitest'
import type { Target } from '@/protocol/generated'
import {
  divideSentence,
  divisionAnswer,
  evenShares,
  judgeAims,
  judgeShares,
  mostFor,
  setAim,
  setShare,
} from './divideText'

describe('evenShares', () => {
  it.each<[number, number, number[]]>([
    [3, 1, [3]],
    [3, 2, [2, 1]],
    [4, 2, [2, 2]],
    [7, 3, [3, 2, 2]],
    [10, 4, [4, 2, 2, 2]],
    [2, 2, [1, 1]],
    [2, 3, [1, 1, 1]],
    [5, 0, []],
  ])('gives %i among %i the shares %j', (total, count, shares) => {
    expect(evenShares(total, count)).toEqual(shares)
  })

  it.each([
    [6, 3],
    [11, 4],
    [9, 9],
  ])('adds up to the total of %i among %i', (total, count) => {
    expect(evenShares(total, count).reduce((a, b) => a + b, 0)).toBe(total)
  })
})

describe('mostFor and setShare', () => {
  it.each<[string, number[], number, number, number, number[]]>([
    ['more while some is left', [1, 1, 1], 5, 0, 3, [3, 1, 1]],
    ['no more than the others leave', [1, 2], 5, 0, 9, [3, 2]],
    ['nothing more when nothing is left', [2, 2], 4, 0, 9, [2, 2]],
    ['not below one', [2, 2], 4, 1, 0, [2, 1]],
    ['not below one, negative', [2, 2], 4, 1, -3, [2, 1]],
    ['a fraction rounds', [2, 2], 5, 0, 2.6, [3, 2]],
    ['nothing typed keeps it', [2, 2], 4, 0, Number.NaN, [2, 2]],
  ])('%s', (_what, shares, total, index, wanted, expected) => {
    expect(setShare(shares, index, wanted, total)).toEqual(expected)
  })

  it('names the most a row may hold', () => {
    expect(mostFor([2, 1, 1], 0, 6)).toBe(4)
    expect(mostFor([2, 1, 1], 1, 6)).toBe(3)
    expect(mostFor([1, 1], 0, 1)).toBe(1)
  })
})

describe('tokens that enter attacking', () => {
  it.each<[number, number, number[]]>([
    [200, 3, [68, 66, 66]],
    [2, 3, [2, 0, 0]],
    [6, 3, [2, 2, 2]],
  ])('splits %i among %i as %j', (total, count, shares) => {
    expect(evenShares(total, count, 0)).toEqual(shares)
  })

  it.each<[string, number[], number, number, number[]]>([
    ['one more comes from the fullest', [2, 5, 3], 0, 3, [3, 4, 3]],
    ['of several fullest from the last', [2, 4, 4], 0, 3, [3, 4, 3]],
    ['one more takes a token without a target first', [2, 3, 3], 0, 4, [4, 3, 3]],
    ['all at one', [2, 5, 3], 2, 10, [0, 0, 10]],
    ['more than there are', [2, 5, 3], 2, 99, [0, 0, 10]],
    ['one less stays without a target', [2, 5, 3], 1, 4, [2, 4, 3]],
    ['none', [2, 5, 3], 1, -1, [2, 0, 3]],
    ['nothing typed keeps it', [2, 5, 3], 1, Number.NaN, [2, 5, 3]],
  ])('%s', (_what, shares, index, wanted, expected) => {
    expect(setAim(shares, index, wanted, 10)).toEqual(expected)
  })

  it.each<[number[], boolean, string]>([
    [[10, 0, 0], true, 'All 10 attack.'],
    [[3, 0, 0], false, '7 of 10 attack nothing yet.'],
    [[10, 1, 0], false, '1 too many.'],
  ])('%j is legal: %s', (shares, legal, status) => {
    expect(judgeAims(10, shares)).toMatchObject({ legal, status })
  })
})

describe('judgeShares', () => {
  it.each<[string, number, number[], boolean, number, string]>([
    ['exact', 3, [2, 1], true, 0, 'All 3 given out.'],
    ['some left', 5, [2, 1], false, 2, '2 left to give.'],
    ['too many', 3, [2, 2], false, -1, '1 too many.'],
    ['one left', 4, [1, 2], false, 1, '1 left to give.'],
    ['too small a total', 2, [1, 1, 1], false, -1, 'There is not enough to give each target 1.'],
    ['no target', 3, [], false, 3, 'There is nothing to divide among.'],
  ])('%s', (_what, total, shares, legal, left, status) => {
    expect(judgeShares(total, shares)).toEqual({ legal, left, status })
  })
})

describe('judgeShares of an amount that may be given out in part', () => {
  it.each<[string, number, number[], boolean, number, string]>([
    ['all of it', 3, [2, 1], true, 0, 'All 3 given out.'],
    ['part of it', 5, [2, 1], true, 2, '2 not given out.'],
    ['too many', 3, [2, 2], false, -1, '1 too many.'],
  ])('%s', (_what, total, shares, legal, left, status) => {
    expect(judgeShares(total, shares, true)).toEqual({ legal, left, status })
  })
})

describe('the sentence and the answer', () => {
  it.each([
    [
      'Forked Bolt',
      'Divide 2 damage among the targets.',
      2,
      'Forked Bolt: Divide 2 damage among the targets. Each target gets at least 1.',
    ],
    ['Forked Bolt', '', 2, 'Forked Bolt: divide 2 among the targets. Each target gets at least 1.'],
  ])('asks as "%s" with "%s"', (asker, text, total, sentence) => {
    expect(divideSentence(asker, text, total)).toBe(sentence)
  })

  it('pairs each target with its share', () => {
    const targets: Target[] = [{ Player: 1 }, { Object: { id: 9, counter: 0 } }]
    expect(divisionAnswer(targets, [2, 1])).toEqual({
      DivideAmount: {
        Division: [
          [{ Player: 1 }, 2],
          [{ Object: { id: 9, counter: 0 } }, 1],
        ],
      },
    })
  })
})
