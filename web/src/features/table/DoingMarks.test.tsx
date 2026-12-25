// Goal: the words of a state mark are never cut across: at every width a mark writes its label whole, in whole short words or in an abbreviation with a period (a name of one word with an ellipsis, so it never reads as another word), within the lines it has, and falls back to its sign alone where not even that fits; a color or a player keeps its sign; the counters that change what happens next come first when some have no room; and a grant another mark tells is not told twice.
import { describe, expect, it } from 'vitest'
import { foldCounters } from './cardModel'
import type { CounterChip } from './cardModel'
import { itemsOf, untold } from './attachMarks'
import type { Attach } from './attachMarks'
import { doingWords } from './DoingMarks'
import type { Doing } from './doing'
import { markPx } from './markLayout'

const mark = (over: Partial<Doing>): Doing => ({
  key: 'k',
  kind: 'chosen',
  label: 'Elf',
  words: 'w',
  ...over,
})
const MARKS: readonly Doing[] = [
  mark({}),
  mark({ label: '3' }),
  mark({ label: 'Blue', colors: ['Blue'] }),
  mark({ label: 'Bo', seat: 1 }),
  mark({ kind: 'owner', label: 'Back to Bo', brief: "Bo's", seat: 1, soon: true }),
  mark({ kind: 'owner', label: "Marguerite's", seat: 1 }),
  mark({ kind: 'leaves', label: 'Sacrifice', soon: true }),
  mark({ kind: 'restrict', label: "Can't attack or block", brief: 'Pacified' }),
  mark({ kind: 'restrict', label: 'Goaded, No abilities' }),
  mark({ kind: 'holds', label: 'Emrakul, the Aeons Torn', title: true }),
  mark({ kind: 'holds', label: 'Counterspell', title: true }),
]

describe('doingWords', () => {
  it.each(MARKS.map((one) => [one.label, one] as const))('writes "%s" whole or not at all', (_, one) => {
    for (let span = 30; span <= 240; span += 1) {
      for (const lines of [1, 2]) {
        const found = doingWords(one, span, 11, lines)
        expect(found.lines.length).toBeLessThanOrEqual(lines)
        expect(found.lines.length > 0 || found.sign).toBe(true)
        for (const line of found.lines)
          expect(markPx(line, 11), `${line} in ${span}`).toBeLessThanOrEqual(span + (found.tight ? 4 : 0))
        if (one.colors !== undefined) expect(found.sign).toBe(true)
        // A player without their dot is named, or the card goes back.
        if (one.seat !== undefined && !found.sign) expect(found.lines.join(' ')).toMatch(/Bo|Mar|Back/)
      }
    }
    expect(doingWords(one, 240, 11, 2)).toEqual({ lines: [one.label.replace(', No', ' No')], sign: true })
  })
})

describe('a card of 54 px', () => {
  it.each([
    [{ kind: 'owner', label: "Bo's", seat: 1 }, ["Bo's"]],
    [{ kind: 'owner', label: "Marguerite's", seat: 1 }, ['Mar…']],
    [{ kind: 'owner', label: 'Back to Bo', brief: "Bo's", least: 'Back', seat: 1, soon: true }, ['Back']],
    [{ kind: 'restrict', label: "Can't attack you", brief: "Can't hit you", least: 'Truce' }, ['Truce']],
    [{ kind: 'restrict', label: "Can't attack or block", brief: 'Pacified' }, ['Pacif.']],
  ] as const)('writes a word for %j', (over, lines) => {
    expect(doingWords(mark(over), 46, 12, 1).lines).toEqual(lines)
    expect(doingWords(mark(over), 42, 12, 1).lines.length, 'a card of 50 px').toBe(1)
  })
})

describe('a name of one word', () => {
  it.each(['Counterspell', 'Lifelinker', 'Shivan'])(
    '%s never reads as another word when it is cut',
    (label) => {
      const one = mark({ kind: 'holds', label, title: true })
      for (let span = 30; span <= 120; span += 1) {
        const [line] = doingWords(one, span, 11, 1).lines
        if (line !== undefined && line !== label) expect(line).toMatch(/^[A-Z][a-z]{2,}…$/)
      }
    },
  )
})

describe('foldCounters', () => {
  const chip = (key: string): CounterChip => ({ key, symbol: key, count: 1, tone: 'plain' })
  const all = ['+1/+1', 'oil', 'stun', 'charge'].map(chip)

  it.each([
    [4, ['+1/+1', 'oil', 'stun', 'charge'], 0],
    [2, ['stun', '+1/+1'], 2],
    [1, ['stun'], 3],
    [0, ['stun'], 3],
  ])('in %i lines', (lines, shown, rest) => {
    const found = foldCounters(all, lines)
    expect(found.shown.map((one) => one.key)).toEqual(shown)
    expect(found.rest).toHaveLength(rest)
  })
})

describe('untold', () => {
  const attach = (id: number, rules: Parameters<typeof itemsOf>[0]): Attach => ({
    id,
    name: `#${id}`,
    foreign: undefined,
    items: itemsOf(rules),
  })
  const all = [
    attach(1, { rules: ['SetController'] }),
    attach(2, { power: 2, toughness: 2, rules: ['CantBlock'] }),
  ]

  it.each([
    [false, false, [1, 2]],
    [true, false, [2]],
    [false, true, [2]],
    [true, true, [2]],
  ])('owner told %s, restrictions told %s', (owner, restrictions, ids) => {
    const left = untold(all, { owner, restrictions })
    expect(left.map((one) => one.id)).toEqual(ids)
    if (restrictions) expect(left[0]?.items.map((item) => item.text)).toEqual(['+2/+2'])
  })
})
