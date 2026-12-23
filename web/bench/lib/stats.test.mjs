// Goal: the interval holds the true difference, the verdict says better, worse, no difference and unclear where each is due, and both are the same every time.
import { describe, expect, test } from 'vitest'
import { interval, share, verdict } from './stats.mjs'

describe('verdict', () => {
  const less = { better: 'less', matters: 1 }
  test.each([
    ['equal', [0, 0, 0, 0, 0], less, 'no difference'],
    ['a change too small to matter', [0.3, 0.2, 0.4, 0.3], less, 'no difference'],
    ['fewer', [-2, -2, -3, -2], less, 'better'],
    ['more', [2, 2, 3, 2], less, 'worse'],
    ['more is better', [2, 2, 3, 2], { better: 'more', matters: 1 }, 'better'],
    ['less where more is better', [-2, -2, -3, -2], { better: 'more', matters: 1 }, 'worse'],
    ['noise', [-9, 9, -8, 10, 0], less, 'unclear'],
  ])('%s', (_, differences, rule, word) => {
    expect(verdict(interval(differences), rule)).toBe(word)
  })
})

describe('interval', () => {
  test('repeats itself and holds the mean', () => {
    const values = Array.from({ length: 40 }, (_, index) => (index % 7) - 2)
    const [one, two] = [interval(values), interval(values)]
    expect(one).toEqual(two)
    expect(one.low).toBeLessThan(one.mean)
    expect(one.high).toBeGreaterThan(one.mean)
  })
  test('a weight moves the mean towards the flows played most', () => {
    expect(interval([0, 4], [3, 1]).mean).toBe(1)
  })
})

test.each([
  [0, 8],
  [4, 8],
  [8, 8],
])('the share of %i in %i lies inside its interval', (hits, tries) => {
  const { mean, low, high } = share(hits, tries)
  expect(low).toBeLessThanOrEqual(mean + 1e-9)
  expect(high).toBeGreaterThanOrEqual(mean - 1e-9)
  expect(low).toBeGreaterThanOrEqual(-1e-9)
  expect(high).toBeLessThanOrEqual(1 + 1e-9)
})
