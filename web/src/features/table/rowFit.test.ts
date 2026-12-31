// Goal: a row of chips never shows half a chip: what fits stands whole, the rest is counted, empty zones give way first and uncounted, and the count's own room is part of the answer.
import { describe, expect, test } from 'vitest'
import { fitRow, sameFit } from './rowFit'
import type { RowItem } from './rowFit'

const chip = (width: number, give = 0, empty = false): RowItem => ({ width, give, empty })

describe('fitRow', () => {
  test.each<[string, RowItem[], number, string, number]>([
    ['everything fits', [chip(40), chip(40), chip(40)], 128, '111', 0],
    ['one px short, the last goes and the count takes room', [chip(40), chip(40), chip(40)], 127, '110', 1],
    ['the count needs the room of a second chip', [chip(40), chip(40), chip(40)], 110, '100', 2],
    ['an empty zone goes first and is not counted', [chip(40), chip(24, 0, true), chip(40)], 84, '101', 0],
    ['a chip that gives way goes before the last', [chip(40, 1), chip(40), chip(40)], 127, '011', 1],
    ['of two that give way the last goes first', [chip(40, 1), chip(40, 1), chip(40)], 127, '101', 1],
    ['a chip that must stay outlasts those before it', [chip(40), chip(40), chip(40, -1)], 110, '001', 2],
    [
      'a chip too wide for what is left does not keep a narrower one out',
      [chip(120), chip(30), chip(30)],
      110,
      '011',
      1,
    ],
    ['nothing fits', [chip(90), chip(90)], 60, '00', 2],
    ['no chips', [], 60, '', 0],
  ])('%s', (_, items, room, kept, more) => {
    const found = fitRow(items, room, 4, 32)
    expect(found.kept.map(Number).join('')).toBe(kept)
    expect(found.more).toBe(more)
  })

  test('the words of a chip with a sign give way before a chip does, the last first', () => {
    const items = [chip(50), { ...chip(80), short: 24 }, { ...chip(70), short: 24 }, chip(24)]
    const at = (room: number) => {
      const { kept, short, more } = fitRow(items, room, 4, 32)
      return [kept, short].map((row) => row.map(Number).join('')).join(' ') + ` ${more}`
    }
    expect(at(236)).toBe('1111 0000 0')
    expect(at(235)).toBe('1111 0010 0')
    expect(at(189)).toBe('1111 0110 0')
    expect(at(133)).toBe('1100 0100 2')
    expect(at(100)).toBe('1000 0000 3')
  })

  test('what stands never needs more than the room, for every room', () => {
    const items = [
      chip(72),
      chip(33, 1),
      chip(24, 0, true),
      { ...chip(110), short: 24 },
      chip(51),
      chip(33, 1),
    ]
    for (let room = 0; room <= 400; room += 1) {
      const { kept, short, more } = fitRow(items, room, 4, 44)
      const widths = items.flatMap((item, at) =>
        kept[at] ? [short[at] ? (item.short ?? item.width) : item.width] : [],
      )
      if (more > 0) widths.push(44)
      const needs = widths.reduce((sum, width) => sum + width, 0) + Math.max(0, widths.length - 1) * 4
      if (widths.length > 1 || more === 0) expect(needs, `room ${room}`).toBeLessThanOrEqual(room)
    }
  })
})

describe('a block of several lines', () => {
  test.each<[string, number[], number, number, number]>([
    ['two chips to a line', [70, 70, 70, 70], 2, 4, 0],
    ['a chip alone on its line where the next does not fit beside it', [100, 100, 100], 3, 3, 0],
    ['the last line keeps the room of the count', [100, 100, 100], 2, 2, 1],
    ['a chip as wide as the row leaves none for the count', [100, 152, 100], 2, 2, 1],
    ['one line', [70, 70, 70], 1, 1, 2],
  ])('%s', (_, widths, lines, kept, more) => {
    const fit = fitRow(
      widths.map((width) => chip(width)),
      152,
      4,
      32,
      lines,
    )
    expect([fit.kept.filter(Boolean).length, fit.more]).toEqual([kept, more])
  })

  test('keeps the room of the count at the end of the last line it uses, however few of its lines that are', () => {
    /** The width used on the last line of the chips that stand, wrapped as the browser wraps them. */
    const lastLine = (widths: readonly number[], kept: readonly boolean[], room: number): number =>
      widths
        .filter((_, at) => kept[at] === true)
        .reduce((used, width) => (used > 0 && used + 4 + width <= room ? used + 4 + width : width), 0)
    for (const widths of [
      [170, 96],
      [96, 170],
      [170, 120, 30],
      [60, 60, 170],
      [170, 150],
      [150, 100, 170, 40],
      [200, 200],
    ])
      for (const lines of [1, 2, 3, 4])
        for (const reserve of [32, 44, 62]) {
          const items = widths.map((width) => ({ width, give: 0, empty: false }))
          const { kept, more } = fitRow(items, 152, 4, reserve, lines)
          const at = [widths, lines, reserve]
          expect([at, more > 0]).toEqual([at, true])
          expect([at, lastLine(widths, kept, 152) <= 152 - reserve]).toEqual([at, true])
        }
  })

  test('shows more the more lines it has, and counts what it does not show', () => {
    const widths = [90, 40, 120, 30, 60, 60, 152, 20, 75]
    let before = 0
    for (let lines = 1; lines <= 9; lines += 1) {
      const fit = fitRow(
        widths.map((width) => chip(width)),
        152,
        4,
        32,
        lines,
      )
      const kept = fit.kept.filter(Boolean).length
      expect(kept + fit.more).toBe(widths.length)
      expect(kept).toBeGreaterThanOrEqual(before)
      before = kept
    }
    expect(before).toBe(widths.length)
  })
})

describe('sameFit', () => {
  const row = [chip(40), chip(40), chip(40), chip(20)]
  test.each<[string, number, boolean]>([
    ['a wider count takes the room of no chip', 134, true],
    ['a wider count would hide a chip', 120, false],
  ])('%s', (_, room, same) => {
    expect(fitRow(row, room, 4, 32).more).toBeGreaterThan(0)
    expect(sameFit(fitRow(row, room, 4, 32), fitRow(row, room, 4, 44))).toBe(same)
  })

  test('the words of a chip count as much as the chip', () => {
    const fit = { kept: [true, true], short: [false, false], more: 1 }
    expect(sameFit(fit, { ...fit, short: [false, true] })).toBe(false)
    expect(sameFit(fit, { ...fit })).toBe(true)
  })
})
