// Goal: what a press changed is read right (words new to the screen, boxes that moved), and so is where a press lands.
import { afterEach, expect, test, vi } from 'vitest'
import { exposed, moved, newWords } from './page.mjs'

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

afterEach(() => {
  vi.unstubAllGlobals()
  document.body.replaceChildren()
})

/** A card of 40 by 80 px at `x`, `y`, the only thing a press can reach. */
function card(x, y) {
  const made = document.createElement('button')
  made.dataset.objectId = '7'
  made.getBoundingClientRect = () => new DOMRect(x, y, made.isConnected ? 40 : 0, made.isConnected ? 80 : 0)
  document.body.append(made)
  document.elementFromPoint = () => made
  return made
}

test.each([
  ['a page that fits', 0, 0],
  ['a page wider than the phone, seen shifted', 6, 51],
])('%s is pressed where it is seen', (_, offsetLeft, offsetTop) => {
  vi.stubGlobal('visualViewport', { offsetLeft, offsetTop })
  expect(exposed(card(100, 200))).toMatchObject({
    x: 120 - offsetLeft,
    y: 240 - offsetTop,
    size: 40,
    box: [100 - offsetLeft, 200 - offsetTop, 40, 80],
  })
})

test('a card rebuilt between two looks is found again', () => {
  const old = card(100, 200)
  old.remove()
  card(300, 100)
  expect(exposed(old)).toMatchObject({ x: 320, y: 140 })
})
