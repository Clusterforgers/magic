// Goal: the model of an expert's time grows with distance, with smaller targets, with presses and with questions, and never with anything else.
import { expect, test } from 'vitest'
import { KLM, expertTime, pointing } from './klm.mjs'

const window = { width: 1000, height: 800 }
const step = (x, y, size, asks = false) => ({ x, y, size, asks })

test.each(['mouse', 'touch'])('%s: further and smaller take longer', (device) => {
  for (const size of [10, 24, 44, 100])
    for (const distance of [50, 200, 800]) {
      expect(pointing(distance * 2, size, device)).toBeGreaterThan(pointing(distance, size, device))
      expect(pointing(distance, size / 2, device)).toBeGreaterThan(pointing(distance, size, device))
    }
  expect(pointing(0, 40, device)).toBe(0)
})

test('a question costs the time to decide and a press its own', () => {
  const plain = expertTime([step(500, 400, 40)], window)
  expect(plain).toEqual({ ms: KLM.press, travel: 0 })
  expect(expertTime([step(500, 400, 40, true)], window).ms).toBe(KLM.press + KLM.mental)
  expect(expertTime([step(500, 400, 40), step(500, 400, 40)], window).ms).toBe(2 * KLM.press)
})

test('the travel starts in the middle and goes from target to target', () => {
  expect(expertTime([step(500, 500, 40), step(800, 500, 40)], window).travel).toBe(400)
})

test('a target out of sight costs a scroll', () => {
  const hidden = { ...step(500, 400, 40), scrolled: true }
  expect(expertTime([hidden], window).ms).toBe(KLM.scroll + KLM.press)
})

test.each([8, 27, 44, 200])(
  'a pointer that rests on a target of %i px does not travel to its middle',
  (size) => {
    const again = (by) =>
      expertTime([step(500, 400, size), step(500, 400 + by, size), step(500, 400, size)], window)
    expect(again(size / 2)).toEqual({ ms: 3 * KLM.press, travel: 0 })
    expect(again(size).travel).toBe(2 * size)
  },
)

test('a walk by keyboard costs every key and no travel', () => {
  expect(expertTime([{ keys: 5, asks: true }], window)).toEqual({ ms: KLM.mental + 5 * KLM.key, travel: 0 })
})

test.each([
  ['rest', 0],
  ['right', KLM.press],
  ['hold', KLM.press + KLM.hold],
  ['wheel', KLM.scroll],
  ['swipe', KLM.scroll],
])('%s costs what the hand does and no more', (how, ms) => {
  expect(expertTime([{ ...step(500, 400, 40), how }], window).ms).toBe(ms)
})
