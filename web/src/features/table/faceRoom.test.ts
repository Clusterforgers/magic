// Goal: a text face gives its marks whole rows by leaving out what a player needs least in play, in one order (second lines, the type, the cost, the keywords, the name's second line), is whole without marks where it holds them, keeps the cost of a card still to be paid, never promises more rows than its height holds and never takes a line back when it grows; and marks flow into rows as the browser lays them.
import { describe, expect, it } from 'vitest'
import { faceRoom, flowOf, footRows, MARK_ROW_PX, rowsOf } from './faceRoom'
import type { FaceRoom, FaceWants } from './faceRoom'

const wants: FaceWants = {
  height: 135,
  namePx: 12,
  nameLines: 2,
  costLines: 1,
  pays: false,
  type: true,
  keywords: true,
  foot: 0,
  stat: true,
  low: false,
  rows: 0,
  least: 1,
}
const HEIGHTS = Array.from({ length: 60 }, (_, at) => 24 + at * 5)
const PARTS: Partial<FaceWants>[] = [1, 2].flatMap((nameLines) =>
  [0, 1, 2].flatMap((costLines) =>
    [true, false].flatMap((keywords) =>
      [true, false].map((pays) => ({ nameLines, costLines, keywords, pays })),
    ),
  ),
)
const lines = (room: FaceRoom): number => room.name + room.type + room.keywords + Number(room.cost)

describe('faceRoom', () => {
  it.each([
    [0, { name: 2, type: 2, keywords: 2, cost: true }],
    [1, { name: 2, type: 1, keywords: 1, cost: true }],
    [2, { name: 2, type: 0, keywords: 1, cost: true }],
    [3, { name: 2, type: 0, keywords: 1, cost: false }],
    [4, { name: 2, type: 0, keywords: 0, cost: false }],
    [9, { name: 2, type: 0, keywords: 0, cost: false }],
  ])('leaves out the least needed parts for %i rows', (rows, expected) => {
    expect(faceRoom({ ...wants, rows })).toMatchObject(expected)
  })

  it('keeps the cost of a card that is still to be paid', () => {
    for (const height of HEIGHTS)
      for (const rows of [0, 1, 3, 9])
        expect(faceRoom({ ...wants, height, rows, pays: true }).cost).toBe(true)
  })

  it('takes the second line of the name only where the marks would not stand in their fewest rows', () => {
    for (const height of HEIGHTS)
      for (const least of [1, 2, 3]) {
        const room = faceRoom({ ...wants, height, rows: 5, least })
        const named = faceRoom({ ...wants, height, rows: 5, least: 0 })
        expect(room.name).toBe(named.rows < least ? 1 : 2)
      }
  })

  it('gives rows that the height holds and all it has when it leaves something out', () => {
    for (const height of HEIGHTS)
      for (const part of PARTS)
        for (const rows of [1, 2, 3, 6]) {
          const room = faceRoom({ ...wants, ...part, height, rows })
          const text = 15 * (room.name + room.type + (part.keywords === true ? room.keywords : 0))
          expect(room.rows * MARK_ROW_PX + (room.rows > 0 ? text : 0), `${height}`).toBeLessThan(
            Math.max(height, 1),
          )
          expect(room.rows).toBeGreaterThanOrEqual(0)
          if (room.rows < rows) expect(room).toMatchObject({ type: 0, keywords: 0 })
        }
  })

  it('never takes a line back when the card grows', () => {
    for (const part of PARTS)
      for (const rows of [1, 2, 3]) {
        const all = HEIGHTS.map((height) => lines(faceRoom({ ...wants, ...part, height, rows })))
        expect(all).toEqual([...all].sort((a, b) => a - b))
      }
  })
})

describe('the rows of marks', () => {
  it('fills a row as far as it goes and makes it as high as its highest mark', () => {
    expect(rowsOf([], 80)).toBe(0)
    expect(rowsOf([{ px: 39 }, { px: 39 }], 80)).toBe(1)
    expect(rowsOf([{ px: 40 }, { px: 39 }], 80)).toBe(2)
    expect(rowsOf([{ px: 20 }, { px: 40, lines: 2 }, { px: 60 }], 80)).toBe(3)
    expect(flowOf([{ px: 30 }, { px: 30 }], 80)).toEqual({ rows: 1, left: 18 })
  })

  it('takes no more rows as the slot widens and one for each mark in a narrow one', () => {
    const marks = [46, 60, 33, 20].map((px) => ({ px }))
    expect(rowsOf(marks, 1)).toBe(marks.length)
    const all = Array.from({ length: 60 }, (_, at) => rowsOf(marks, 20 + at * 4))
    expect(all).toEqual([...all].sort((a, b) => b - a))
  })
})

describe('footRows', () => {
  it.each([
    [44, 1],
    [72, 1],
    [140, 3],
    [210, 4],
    [224, 5],
  ])('gives a picture %i px high %i rows at its foot', (height, rows) => {
    expect(footRows(height)).toBe(rows)
  })
})
