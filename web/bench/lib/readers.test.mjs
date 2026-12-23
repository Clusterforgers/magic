// Goal: every flow of every version gets its number of readers, no reader sees a flow twice, the order differs, and an answer counts only where the right target stands.
import { describe, expect, test } from 'vitest'
import { lands, packets, scoreAll, starts } from './readers.mjs'

const flows = Array.from({ length: 23 }, (_, index) => `flow-${index}`)

describe.each([[['a']], [['a', 'b']]])('packets for %j', (sides) => {
  test.each([
    [8, 10],
    [8, 4],
    [3, 50],
  ])('%i readers, %i pictures each', (readers, packet) => {
    const made = packets(flows, sides, { readers, packet, seed: 5 })
    for (const flow of flows)
      for (const side of sides) {
        const seen = made
          .flatMap((one) => one.items)
          .filter((item) => item.flow === flow && item.side === side)
        expect(seen).toHaveLength(readers)
      }
    for (const { items } of made) {
      expect(new Set(items.map((item) => item.flow)).size).toBe(items.length)
      expect(items.length).toBeLessThanOrEqual(packet)
      expect(JSON.stringify(items.map((item) => item.picture))).not.toMatch(/flow|-[ab]\b/)
    }
    expect(packets(flows, sides, { readers, packet, seed: 5 })).toEqual(made)
  })
})

test.each([
  [{ x: 110, y: 110 }, true],
  [{ x: 90, y: 100 }, true],
  [{ x: 80, y: 100 }, false],
  [{ x: 110, y: 190 }, false],
])('%j lands: %s', (answer, hit) => {
  expect(lands(answer, [[100, 100, 60, 40]])).toBe(hit)
})

test('an answer is scored against the version it was shown', () => {
  const at = (box) => [{ ok: true, steps: [{ box }] }]
  const run = {
    sizes: [{ name: 'wide' }],
    flows: [
      { id: 'f', asks: '/attack/i', plays: { wide: { a: at([0, 0, 50, 50]), b: at([500, 500, 50, 50]) } } },
    ],
  }
  const key = ['a', 'b'].map((side) => ({ name: side, items: [{ flow: 'f', side, picture: 'p.png' }] }))
  const answer = { 'p.png': { x: 510, y: 510, what: '', asks: 'Choose who attacks.' } }
  const { flows: found } = scoreAll(run, key, { a: answer, b: answer })
  expect([found.f.a.click.mean, found.f.b.click.mean, found.f.a.asks.mean]).toEqual([0, 1, 1])
})

test('another press that starts as good a way is right too', () => {
  const play = { ok: true, steps: [{ box: [0, 0, 50, 50] }], start: { also: [[300, 300, 50, 50]] } }
  const flow = { plays: { wide: { a: [play, { ok: false, steps: [] }] } } }
  expect(starts(flow, 'a', 'wide')).toEqual([
    [0, 0, 50, 50],
    [300, 300, 50, 50],
  ])
})
