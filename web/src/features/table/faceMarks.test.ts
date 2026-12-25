// Goal: every mark a text face draws stands whole at every width, upright and on its side: words where all of them fit, else signs with the counters folded in words; what the card is doing comes before the attachments and those before who checked its rules; and a card with one mark keeps more of itself than one with many.
import { describe, expect, it } from 'vitest'
import { itemsOf } from './attachMarks'
import type { Attach } from './attachMarks'
import type { CounterChip, StatusChip } from './cardModel'
import { counterBoxes } from './counterMarks'
import { doingBoxes } from './DoingMarks'
import type { Doing } from './doing'
import { faceMarks } from './faceMarks'
import type { FaceBox, FaceState } from './faceMarks'
import { rowsOf } from './faceRoom'
import { markPx } from './markLayout'
import { signPx, statusGlyph } from './narrowMarks'

const chip = (label: string): StatusChip => ({ kind: 'role', label, tone: 'plain' })
const counter = (key: string, count = 1): CounterChip => ({ key, count, symbol: key, tone: 'plain' })
const plus: CounterChip = { key: '+1/+1', count: 3, symbol: '+1/+1', tone: 'up' }
const attach = (id: number, power: number): Attach => ({
  id,
  name: `#${id}`,
  foreign: undefined,
  gives: { power, keywords: ['Trample'] },
  items: itemsOf({ power, keywords: ['Trample'] }),
})
const goaded: Doing = {
  key: 'g',
  kind: 'restrict',
  label: "Can't attack or block",
  brief: 'Pacified',
  words: 'w',
}

const NONE: FaceState = {
  chips: [],
  doings: [],
  counters: [],
  attaches: [],
  paired: false,
  unattached: false,
  revealed: false,
}
const STATES: Record<string, FaceState> = {
  tapped: { ...NONE, chips: [chip('Tapped')] },
  fighting: { ...NONE, chips: ['Tapped', 'Attacking', '3 dmg'].map(chip), counters: [plus] },
  counters: { ...NONE, counters: [plus, counter('stun', 2), counter('shield'), counter('charge', 4)] },
  held: { ...NONE, chips: [chip('Sick')], doings: [goaded], read: 'Unverified' },
  armed: { ...NONE, chips: [chip('Sick')], attaches: [1, 2, 3, 4, 5].map((n) => attach(n, n)) },
  hung: { ...NONE, host: 'Grizzly Bears', protector: 'Bo', paired: true, note: 'my best card' },
  all: {
    chips: ['Tapped', 'Attacking', '3 dmg'].map(chip),
    doings: [goaded, { ...goaded, key: 'h', kind: 'holds', label: 'Serra Angel', title: true }],
    counters: [plus, counter('stun', 2), counter('oil')],
    attaches: [attach(1, 2)],
    host: 'Emrakul, the Aeons Torn',
    paired: true,
    unattached: false,
    revealed: true,
    read: 'Read',
  },
}

/** The box of a face `width` px wide, as `TextFace` measures it. */
function box(width: number, turned = false): FaceBox {
  const narrow = width < 76
  const height = turned ? (width * 5) / 7 : (width * 7) / 5
  const full = !turned && !narrow
  return {
    parts: {
      height,
      namePx: 12,
      nameLines: narrow ? 1 : 2,
      costLines: full ? 1 : 0,
      pays: false,
      type: full,
      keywords: full,
      foot: 0,
      stat: true,
      low: turned && height < 72,
    },
    span: width - 10,
    fontPx: 12,
    narrow,
  }
}

const WIDTHS = [44, 52, 60, 70, 76, 84, 90, 96, 104, 112, 160, 240]

describe.each(Object.entries(STATES))('a card that is %s', (_name, state) => {
  it.each(WIDTHS.flatMap((width) => [false, true].map((turned) => [width, turned] as const)))(
    'draws whole marks in the rows it has at %i px (turned: %s)',
    (width, turned) => {
      const face = box(width, turned)
      const found = faceMarks(state, face)
      const lead = found.chips.map(({ chip: one, sign }) => ({
        px: sign ? signPx(statusGlyph(one), 12) : markPx(one.label, 12),
      }))
      const marks = [...lead, ...doingBoxes(found.doings, 12), ...counterBoxes(found.counters, 12)]
      expect(rowsOf(marks, face.span)).toBeLessThanOrEqual(Math.max(1, found.rows))
      // A row may end a hair past the measured width, which rounds up.
      for (const mark of marks) if (width >= 60) expect(mark.px).toBeLessThanOrEqual(face.span + 1)
      if (width >= 76 && !turned) {
        expect(found.chips).toHaveLength(state.chips.length)
        expect(found.doings.length > 0).toBe(state.doings.length > 0)
        expect(found.counters.length > 0).toBe(state.counters.length > 0)
      }
    },
  )
})

describe('faceMarks', () => {
  it('writes words where all of them fit and signs where they do not', () => {
    const signs = (state: FaceState, width: number, turned = false): boolean[] =>
      faceMarks(state, box(width, turned)).chips.map((one) => one.sign)
    expect(signs(STATES.fighting ?? NONE, 240)).toEqual([false, false, false])
    expect(signs(STATES.all ?? NONE, 84)).toEqual([true, true, true])
    expect(signs(STATES.tapped ?? NONE, 60)).toEqual([true])
    // A word wider than the row is a sign beside words that fit.
    expect(signs({ ...NONE, chips: ['Copy', 'Summoning sick today'].map(chip) }, 90)).toEqual([false, true])
  })

  it('leaves a card without marks whole and one with a word most of itself', () => {
    expect(faceMarks(NONE, box(96))).toMatchObject({ name: 2, type: 2, keywords: 2, cost: true })
    const one = faceMarks({ ...NONE, chips: [chip('Sick')] }, box(96))
    expect(one).toMatchObject({ name: 2, type: 1, keywords: 1, cost: true })
    expect(one.chips[0]?.sign).toBe(false)
  })

  it('takes no word from another mark to say who checked its rules', () => {
    for (const state of Object.values(STATES))
      for (const width of WIDTHS)
        for (const turned of [false, true]) {
          const said = faceMarks({ ...state, read: 'Unverified' }, box(width, turned))
          const without = faceMarks({ ...state, read: undefined }, box(width, turned))
          for (const [at, one] of said.chips.entries())
            if (one.sign) expect(without.chips[at]?.sign).toBe(true)
          expect(said.counters.length).toBeGreaterThanOrEqual(without.counters.length)
        }
  })

  it('keeps the whole name of a low card on its side that is only tapped, and gives a line of it for a mark', () => {
    expect(faceMarks(STATES.tapped ?? NONE, box(80, true)).name).toBe(2)
    expect(faceMarks({ ...NONE, counters: [plus] }, box(80, true)).name).toBe(1)
  })

  it('leaves out who checked the rules before a mark of what the card does', () => {
    for (const width of WIDTHS)
      for (const turned of [false, true]) {
        const found = faceMarks(STATES.all ?? NONE, box(width, turned))
        if (found.later.has('read')) expect(found.later.has('host')).toBe(true)
        if (width >= 96 && !turned) expect(found.later.has('host')).toBe(true)
      }
  })

  it('sums what the attachments give in the rows that are left', () => {
    expect(faceMarks(STATES.armed ?? NONE, box(96)).grantRows).toBeGreaterThanOrEqual(2)
    expect(faceMarks(STATES.armed ?? NONE, box(60)).grantRows).toBe(0)
  })
})
