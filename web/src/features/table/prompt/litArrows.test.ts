// Goal: among what a question lights, an arrow goes to the nearest thing that way whatever stands between, follows a row to its end before it changes rows, stays where nothing is that way, and Home and End keep to one board; on any layout of boards every lit card is reached by the arrows alone.
import { describe, expect, it } from 'vitest'
import { litStep, nearestThatWay } from './litArrows'

const KEYS = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']
const card = (x: number, y: number) => ({
  left: x * 70,
  top: y * 100,
  right: x * 70 + 60,
  bottom: y * 100 + 84,
})

describe('an arrow', () => {
  // Row 0 has lit cards in columns 0, 3 and 9; row 1 in 1 and 8; row 4, another board, in 5.
  const boxes = [card(0, 0), card(3, 0), card(9, 0), card(1, 1), card(8, 1), card(5, 4)]
  it.each([
    [0, 'ArrowRight', 1],
    [1, 'ArrowRight', 2],
    [2, 'ArrowRight', null],
    [2, 'ArrowLeft', 1],
    [0, 'ArrowDown', 3],
    [2, 'ArrowDown', 4],
    [3, 'ArrowRight', 4],
    [4, 'ArrowDown', 5],
    [5, 'ArrowUp', 4],
    [0, 'ArrowUp', null],
    [0, 'Enter', null],
  ])('from card %i with %s goes to %s', (from, key, to) => {
    expect(nearestThatWay(boxes, from, key)).toBe(to)
  })
})

describe('every lit card', () => {
  it('is reached by the arrows alone, on 500 layouts', () => {
    let seed = 7
    const upTo = (most: number): number => {
      seed = (seed * 48_271) % 2_147_483_647
      return seed % most
    }
    for (let layout = 0; layout < 500; layout += 1) {
      const places = new Set(Array.from({ length: 1 + upTo(60) }, () => `${upTo(20)},${upTo(8)}`))
      const boxes = [...places].map((place) => {
        const [x = 0, y = 0] = place.split(',').map(Number)
        return card(x, y)
      })
      const seen = new Set([0])
      for (const at of seen)
        for (const key of KEYS) {
          const to = nearestThatWay(boxes, at, key)
          if (to !== null) seen.add(to)
        }
      expect(seen.size, [...places].join(' ')).toBe(boxes.length)
    }
  })
})

describe('Home and End', () => {
  it.each([
    ['Home', 2, 1],
    ['End', 1, 3],
    ['Home', 4, 4],
    ['End', 0, 0],
  ])('%s from card %i goes to card %i, on its own board', (key, from, to) => {
    document.body.innerHTML = [[0], [1, 2, 3], [4]]
      .map(
        (ids, seat) =>
          `<section data-seat="${seat}">${ids.map((id) => `<button>${id}</button>`).join('')}</section>`,
      )
      .join('')
    const lit = [...document.querySelectorAll('button')]
    const at = lit[from]
    if (at === undefined) throw new Error('a card expected')
    expect(litStep(lit, at, key)?.textContent).toBe(String(to))
  })
})
