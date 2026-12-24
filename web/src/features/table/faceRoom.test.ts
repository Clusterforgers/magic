// Goal: a text face gives its marks whole rows by leaving out what a player needs least in play (the type, then the cost, then the keywords), is whole without marks, and never promises more rows than its height holds, at every height, name, cost and number of marks.
import { describe, expect, it } from 'vitest'
import { faceRoom, MARK_ROW_PX } from './faceRoom'

const wants = { height: 129, nameLines: 2, cost: true, stat: true, keywords: true, rows: 0 }

describe('faceRoom', () => {
  it.each([
    [0, { type: 2, keywords: 2, cost: true }],
    [1, { type: 1, keywords: 1, cost: true }],
    [2, { type: 0, keywords: 1, cost: true }],
    [3, { type: 0, keywords: 1, cost: false }],
    [4, { type: 0, keywords: 0, cost: false }],
    [9, { type: 0, keywords: 0, cost: false }],
  ])('leaves out the least needed parts for %i rows', (rows, expected) => {
    expect(faceRoom({ ...wants, rows })).toMatchObject(expected)
  })

  it('gives rows that the height holds', () => {
    for (let height = 60; height <= 340; height += 20)
      for (const nameLines of [1, 2])
        for (const cost of [true, false])
          for (const rows of [1, 2, 3, 6]) {
            const room = faceRoom({ ...wants, height, nameLines, cost, rows })
            expect(room.rows, `${height}`).toBeGreaterThanOrEqual(1)
            if (room.rows > 1) expect(room.rows * MARK_ROW_PX + nameLines * 15).toBeLessThan(height)
          }
  })
})
