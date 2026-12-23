// Goal: what a press changed is read right: words new to the screen and boxes that moved.
import { expect, test } from 'vitest'
import { moved, newWords } from './page.mjs'

test.each([
  ['nothing new', { Keep: 1 }, { Keep: 1 }, 0],
  ['a word gone', { Keep: 1, Undo: 1 }, { Keep: 1 }, 0],
  ['a word more often', { Forest: 1 }, { Forest: 3 }, 2],
  ['a clock that ticks', { '0:09': 1 }, { '0:10': 1 }, 0],
  ['new words', {}, { Pay: 1, for: 1, me: 1 }, 3],
])('%s', (_, before, after, count) => {
  expect(newWords(before, after)).toBe(count)
})

test.each([
  ['a box that stands still', [0, 0, 10, 10], 0],
  ['a hair', [3, 0, 10, 10], 0],
  ['moved', [0, 9, 10, 10], 1],
  ['grown', [0, 0, 10, 30], 1],
])('%s', (_, box, count) => {
  expect(moved({ one: [0, 0, 10, 10], gone: [0, 0, 1, 1] }, { one: box, fresh: [5, 5, 5, 5] }).count).toBe(
    count,
  )
})
