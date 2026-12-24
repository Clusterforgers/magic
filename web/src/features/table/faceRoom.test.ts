// Goal: a text face gives up its quietest lines, in one order, until its marks have a row of their own.

import { describe, expect, it } from 'vitest'

import { faceLines, MARK_ROW_PX, markWidth, wordRows } from './faceRoom'

const heights = Array.from({ length: 40 }, (_, at) => 24 + at * 6)
const parts = [
  { cost: 1, keywords: true },
  { cost: 1, keywords: false },
  { cost: 0, keywords: true },
  { cost: 0, keywords: false },
]

describe('faceLines', () => {
  it('changes nothing on a card without marks', () => {
    for (const height of heights) {
      for (const part of parts) {
        const lines = faceLines({ height, ...part, marks: 0 })
        expect(lines.type).toBe(2)
        expect(lines.keywords).toBe(part.keywords ? 2 : 0)
      }
    }
  })

  it('takes the keywords first, then the type line, then the second line of the name', () => {
    for (const height of heights) {
      const lines = faceLines({ height, cost: 1, keywords: true, marks: 1 })
      if (lines.type === 0) expect(lines.keywords).toBe(0)
      if (lines.name < 2) expect(lines.type).toBe(0)
    }
  })

  it('never takes a line back when the card grows', () => {
    for (const part of parts) {
      let before = faceLines({ height: heights[0] ?? 0, ...part, marks: 1 })
      for (const height of heights) {
        const lines = faceLines({ height, ...part, marks: 1 })
        const count = (one: typeof lines) => one.name + one.type + one.keywords
        expect(count(lines)).toBeGreaterThanOrEqual(count(before))
        before = lines
      }
    }
  })

  it('gives a second row of marks only what the lines can spare', () => {
    for (const height of heights) {
      const one = faceLines({ height, cost: 1, keywords: true, marks: 1 })
      const two = faceLines({ height, cost: 1, keywords: true, marks: 2 })
      expect(two.rows).toBeGreaterThanOrEqual(one.rows)
      expect(faceLines({ height, cost: 1, keywords: true, marks: 9 })).toEqual(two)
    }
  })

  it('leaves a row for the marks before it keeps a line that can go', () => {
    for (const height of heights) {
      const lines = faceLines({ height, cost: 1, keywords: true, marks: 1 })
      if (lines.type + lines.keywords > 0)
        expect(lines.rows * MARK_ROW_PX).toBeGreaterThanOrEqual(MARK_ROW_PX)
    }
  })
})

describe('wordRows', () => {
  const words = ['Tapped', 'Attacking', '3 dmg', 'Copy']

  it('takes one row for what fits beside one another and more as the slot narrows', () => {
    expect(wordRows([], 80)).toBe(0)
    expect(wordRows(words, 1000)).toBe(1)
    expect(wordRows(words, 1)).toBe(2 * words.length)
    let before = Infinity
    for (let width = 20; width < 300; width += 7) {
      const rows = wordRows(words, width)
      expect(rows).toBeLessThanOrEqual(before)
      before = rows
    }
  })

  it('counts two rows for a word wider than the slot, which breaks', () => {
    expect(wordRows(['Attacking', 'Copy'], markWidth('Copy'))).toBe(3)
  })
})
