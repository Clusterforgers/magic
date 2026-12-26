// Goal: the report calls a version against itself no different, names every way a flow can get worse, and never calls a version better while a flow played every turn got worse.
import { expect, test } from 'vitest'
import { judge, write } from './report.mjs'

const sizes = [
  { name: 'wide', width: 1400, height: 900, touch: false },
  { name: 'phone', width: 390, height: 844, touch: true },
]
const step = {
  asks: true,
  first: 30,
  opened: 0,
  shift: 0,
  slow: 0,
  moved: 1,
  words: 4,
  size: 48,
  target: 'button Confirm',
}
const played = (count, more = {}) => ({
  ok: true,
  steps: Array.from({ length: count }, () => ({ ...step, ...more })),
  questions: 1,
  time: 1500 + 700 * count,
  small: [],
  audit: [],
  errors: [],
})
const lost = { ok: false, failure: 'step 1', steps: [], errors: [] }
const flow = (id, weight, a, b) => ({
  id,
  goal: `Do ${id}.`,
  weight,
  fewest: { clicks: 1, questions: 1 },
  plays: Object.fromEntries(sizes.map(({ name }) => [name, { a: [a, a], b: [b, b] }])),
})
const many = (a, b, weight = 2) => Array.from({ length: 12 }, (_, index) => flow(`f${index}`, weight, a, b))

test('the same version is no different', () => {
  const found = judge(many(played(2), played(2)), sizes)
  expect(found.verdict).toBe('no difference')
  expect(found.worse).toEqual([])
})

test.each([
  ['fewer presses', played(3), played(2), 'better'],
  ['more presses', played(2), played(3), 'worse'],
  ['smaller targets alone', played(2), played(2, { size: 20 }), 'worse'],
  ['a slower answer alone', played(2), played(2, { first: 400 }), 'worse'],
  ['fewer presses on smaller targets', played(3), played(2, { size: 20 }), 'mixed'],
  ['a flow that cannot be finished', played(2), lost, 'worse'],
])('%s', (_, a, b, word) => {
  expect(judge(many(a, b), sizes).verdict).toBe(word)
})

test('one flow with a slow answer names no flow, for one flow cannot tell', () => {
  const flows = [...many(played(2), played(2)), flow('slow', 1, played(2), played(2, { first: 200 }))]
  expect(judge(flows, sizes).worse).toEqual([])
})

test('a gain on rare flows does not make up for a loss on one played every turn', () => {
  const flows = [...many(played(4), played(2), 1), flow('often', 3, played(1), played(2))]
  const found = judge(flows, sizes)
  expect(found.verdict).not.toBe('better')
  expect(found.worse.map((one) => one.flow.id)).toEqual(['often'])
})

test('a loss at one size is named with the size', () => {
  const one = flow('split', 2, played(2), played(2))
  one.plays.phone.b = [played(3), played(3)]
  const [worse] = judge([one, ...many(played(2), played(2))], sizes).worse
  expect(worse.worse.find((change) => change.id === 'clicks')?.sizes).toEqual(['phone'])
})

test('readers count as a main measure', () => {
  const flows = many(played(2), played(2))
  const read = (mean) => ({ click: { mean }, asks: { mean: 1 } })
  const readers = Object.fromEntries(flows.map((one) => [one.id, { a: read(0.9), b: read(0.4) }]))
  expect(judge(flows, sizes, readers).verdict).toBe('worse')
})

test.each([1, 2])('a report of %i version(s) has a table for every flow', (count) => {
  const flows = many(played(2), played(3))
  const version = { label: 'x', commit: '0123456789', date: '2026-01-01' }
  const text = write({ versions: Array(count).fill(version), sizes, repeats: 2, partial: false, flows })
  for (const one of flows) expect(text).toContain(`### ${one.id}`)
  expect(text.includes('**B is worse than A.**')).toBe(count === 2)
})
