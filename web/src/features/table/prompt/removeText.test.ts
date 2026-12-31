/** Goal: over rows, totals and presses, counters to remove stay between none and what a row holds, never pass the total, move from the fullest row when one more is wanted, are paid for at exactly the total, and are answered one number for each row. */
import { describe, expect, it } from 'vitest'
import type { CountersOn } from '@/protocol/generated'
import {
  judgeTaken,
  mostOf,
  movedFrom,
  pressCard,
  removedAnswer,
  removeLabel,
  rowNote,
  setTaken,
  takenInOrder,
  takenOff,
} from './removeText'

const row = (on: number, count: number, counter: CountersOn['counter'] = '+1/+1'): CountersOn => ({
  on,
  counter,
  count,
})
const FROM = [row(1, 4), row(2, 1), row(3, 2, { Other: 'shield' }), row(3, 1)]

describe('setting a row', () => {
  it.each<[string, number[], number, number, number, number[]]>([
    ['one more', [0, 0, 0, 0], 0, 1, 3, [1, 0, 0, 0]],
    ['no more than it holds', [0, 0, 0, 0], 1, 5, 3, [0, 1, 0, 0]],
    ['no more than the total', [0, 0, 0, 0], 0, 9, 3, [3, 0, 0, 0]],
    ['never below none', [1, 0, 0, 0], 0, -2, 3, [0, 0, 0, 0]],
    ['at the total it comes off the fullest', [2, 1, 0, 0], 2, 1, 3, [1, 1, 1, 0]],
    ['the last of several as full', [1, 1, 0, 0], 3, 1, 2, [1, 0, 0, 1]],
    ['all of it takes from several', [1, 1, 0, 0], 2, 2, 2, [0, 0, 2, 0]],
    ['words are no number', [1, 0, 0, 0], 0, Number.NaN, 3, [1, 0, 0, 0]],
  ])('%s', (_what, taken, at, wanted, total, expected) => {
    expect(setTaken(FROM, taken, at, wanted, total)).toEqual(expected)
  })

  it.each([
    [0, 3, 3],
    [0, 9, 4],
    [1, 3, 1],
    [7, 3, 0],
  ])('row %i of a total of %i gives at most %i', (at, total, most) => {
    expect(mostOf(FROM, at, total)).toBe(most)
  })
})

describe('a press on a card', () => {
  it.each<[string, number[], number, number, number[]]>([
    ['takes one', [0, 0, 0, 0], 1, 3, [1, 0, 0, 0]],
    ['takes another', [1, 0, 0, 0], 1, 3, [2, 0, 0, 0]],
    ['goes on to its next kind', [0, 0, 2, 0], 3, 3, [0, 0, 2, 1]],
    ['gives back when it has no more', [0, 1, 0, 0], 2, 3, [0, 0, 0, 0]],
    ['takes one from another card at the total', [2, 1, 0, 0], 1, 3, [3, 0, 0, 0]],
    ['gives back when it gives the whole total', [3, 0, 0, 0], 1, 3, [0, 0, 0, 0]],
    ['moves one to another card at the total', [1, 0, 0, 0], 2, 1, [0, 1, 0, 0]],
  ])('%s', (_what, taken, on, total, expected) => {
    expect(pressCard(FROM, taken, on, total)).toEqual(expected)
  })
})

describe('what a press did', () => {
  it.each<[string, number[], number[], number | null]>([
    ['one more moves nothing', [0, 1], [1, 1], null],
    ['one moves', [2, 0], [1, 1], 0],
    ['one less moves nothing', [2, 1], [1, 1], null],
  ])('%s', (_what, before, after, expected) => {
    expect(movedFrom(before, after)).toBe(expected)
  })

  it('counts what each card gives over its kinds', () => {
    expect([...takenOff(FROM, [2, 0, 1, 1])]).toEqual([
      [1, 2],
      [3, 2],
    ])
  })
})

describe('the words and the answer', () => {
  it.each<[number, number[], boolean, string]>([
    [3, [0, 0], false, '3 more to choose.'],
    [3, [2, 0], false, '1 more to choose.'],
    [3, [2, 1], true, 'All 3 chosen.'],
    [1, [1, 0], true, 'Chosen.'],
    [1, [1, 1], false, '1 too many.'],
  ])('%i with %j: %s, %s', (total, taken, legal, status) => {
    expect(judgeTaken(total, taken)).toMatchObject({ legal, status })
  })

  it('says what a row holds and keeps', () => {
    expect(rowNote(row(1, 4), 0)).toBe('4 +1/+1 counters')
    expect(rowNote(row(1, 4), 3)).toBe('keeps 1 of 4 +1/+1')
    expect(rowNote(row(1, 1, { Other: 'stun' }), 0)).toBe('1 stun counter')
  })

  it.each([
    [1, [1, 0, 0, 0]],
    [5, [4, 1, 0, 0]],
    [8, [4, 1, 2, 1]],
  ])('%i in order are %j', (total, expected) => {
    expect(takenInOrder(FROM, total)).toEqual(expected)
    expect(removedAnswer(expected)).toEqual({ RemoveCounters: { Removed: expected } })
  })

  it('names the count on the button', () => {
    expect([1, 3].map(removeLabel)).toEqual(['Remove 1 counter', 'Remove 3 counters'])
  })
})
