/** Goal: the counters of a small card are marks with a word for their kind and how many, whole at every width, all of them where they fit, else the ones that matter most and how many kinds are left out in words, so no mark for the rest reads as a bonus to power. */
import { describe, expect, it } from 'vitest'
import type { CounterChip } from './cardModel'
import { counterMarks, counterRows } from './counterMarks'
import { markPx } from './markLayout'

const plus: CounterChip = { key: '+1/+1', count: 3, symbol: '+1/+1', tone: 'up' }
const chip = (key: string, count = 1): CounterChip => ({ key, count, symbol: key, tone: 'plain' })
const MANY = [plus, chip('stun', 2), chip('shield'), chip('indestructible'), chip('charge', 4)]

const texts = (chips: CounterChip[], span: number, rows: number, single = false): string[] =>
  counterMarks(chips, { span, rows, single }).map((mark) => mark.text)

describe('counterMarks', () => {
  it.each<[string, CounterChip[], number, string[]]>([
    ['a bonus with its number', [plus], 90, ['+1/+1 ×3']],
    ['one counter without a number', [chip('stun')], 90, ['stun']],
    ['a kind in words', [chip('stun', 2)], 90, ['stun ×2']],
  ])('says %s', (_what, chips, span, expected) => {
    expect(texts(chips, span, 3)).toEqual(expected)
  })

  it('shows every kind where there is room and says how many it leaves out where not', () => {
    expect(texts(MANY, 90, 9)).toHaveLength(MANY.length)
    const few = texts(MANY, 90, 2, true)
    expect(few).toHaveLength(2)
    expect(few.at(-1)).toBe('4 more')
  })

  it('never writes the rest as a plus and a number, at any size', () => {
    for (let span = 34; span <= 160; span += 6)
      for (let rows = 1; rows <= 5; rows += 1)
        for (const single of [true, false]) {
          const marks = counterMarks(MANY, { span, rows, single })
          expect(marks.length).toBeGreaterThan(0)
          for (const mark of marks) {
            expect(mark.text, `${span}x${rows}`).not.toMatch(/^\+\d+$/)
            expect(mark.words).toMatch(/counters?/)
          }
        }
  })

  it('keeps each mark inside the row of a card of 60 px and more', () => {
    for (let span = 52; span <= 160; span += 6)
      for (const mark of counterMarks(MANY, { span, rows: 9 }))
        expect(markPx(mark.text, 11), mark.text).toBeLessThanOrEqual(span)
  })

  it('counts the rows that all of them take', () => {
    expect(counterRows([], 90)).toBe(0)
    expect(counterRows([plus], 90)).toBe(1)
    expect(counterRows(MANY, 90)).toBeGreaterThan(counterRows(MANY, 300))
  })
})
