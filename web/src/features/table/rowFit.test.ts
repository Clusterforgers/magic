// Goal: a row of chips never shows half a chip: what fits stands whole, the rest is counted, empty zones give way first and uncounted, and the count's own room is part of the answer.
import { describe, expect, test } from 'vitest'
import { fitRow } from './rowFit'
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
