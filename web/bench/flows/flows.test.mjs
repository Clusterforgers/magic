// Goal: every flow is whole (a goal, a check, a path, a floor its path does not undercut, cards that exist) and every kind of question the engine asks has one.
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { expect, test } from 'vitest'
import { stepOf } from '../lib/play.mjs'
import { order } from '../lib/table.mjs'
import { SCREENS } from './screens.mjs'
import { TABLE } from './table.mjs'

const FLOWS = [...TABLE, ...SCREENS]
const KINDS = [
  ...readFileSync(
    path.join(import.meta.dirname, '../../src/protocol/generated/DecisionKind.ts'),
    'utf8',
  ).matchAll(/\{ "(\w+)":/g),
].map((match) => match[1])

test('no two flows share a name', () => {
  expect(new Set(FLOWS.map((flow) => flow.id)).size).toBe(FLOWS.length)
})

test('every kind of question has a flow', () => {
  expect(KINDS.length).toBeGreaterThan(20)
  const met = new Set(TABLE.flatMap((flow) => flow.kinds))
  expect(KINDS.filter((kind) => !met.has(kind))).toEqual([])
  expect([...met].filter((kind) => !KINDS.includes(kind))).toEqual([])
})

test.each(FLOWS.map((flow) => [flow.id, flow]))('%s is whole', (_, flow) => {
  expect(flow.goal).toMatch(/[.!]$/)
  expect([1, 2, 3]).toContain(flow.weight)
  expect(flow.asks).toBeInstanceOf(RegExp)
  expect(flow.done).toBeTypeOf('function')
  const ways = flow.ways ?? [{ steps: flow.steps, touch: flow.touch }]
  for (const steps of ways.flatMap((way) => [way.steps, way.touch ?? way.steps])) {
    expect(steps.length).toBeGreaterThanOrEqual(1)
    // `pass` goes on for as long as the game asks, so it stands last.
    for (const line of steps) if (line !== 'pass') expect(stepOf(line).target).toMatch(/^\w+ ./)
    expect(steps.slice(0, -1)).not.toContain('pass')
  }
  expect(flow.fewest.questions).toBeLessThanOrEqual(flow.fewest.clicks)
  if (flow.table === undefined) expect(flow.path).toMatch(/^\//)
  else expect(order(flow.table).cards.length).toBeGreaterThan(0)
})

test('a payment made at once spares each way it is told of a press', () => {
  const spared = TABLE.flatMap(({ id, ways = [] }) =>
    ways.flatMap((way, at) =>
      way.name === 'the payment made at once' ? [[id, ways[at - 1].steps.length - way.steps.length]] : [],
    ),
  )
  expect(spared.length).toBeGreaterThan(20)
  expect(spared.filter(([, presses]) => presses < 1)).toEqual([])
})
