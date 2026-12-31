// Goal: the parts of a seat's pod column follow from the height of its column and, for the marks alone, the number of cards in its piles: they never need more than the column, fold in one fixed order as it gets lower, never come back in a lower one, and a note keeps its room.
import { describe, expect, it } from 'vitest'
import {
  POD_CRAMPED_COARSE_PX,
  POD_CRAMPED_PX,
  POD_EDGE_PX,
  POD_GAP_PX,
  POD_NOTE_PX,
  POD_PAD_PX,
  POD_PICTURES_PX,
  POD_ROW,
  POD_SNUG_PX,
  POD_SLIM_PX,
  planPod,
} from './cornerFit'
import type { PodInput, PodPlan } from './cornerFit'

const HEIGHTS = Array.from({ length: 180 }, (_, at) => 60 + at * 4)
const POINTERS = [false, true]

/** The px the fixed rows of a plan and its marks take of the column. */
function taken(plan: PodPlan, coarse: boolean): number {
  const by = coarse ? 'coarse' : 'fine'
  const rows: Array<Record<'fine' | 'coarse', number>> = [
    POD_ROW.name,
    POD_ROW.life,
    POD_ROW.piles,
    ...Array<Record<'fine' | 'coarse', number>>(plan.manaLines).fill(POD_ROW.mana),
  ]
  if (plan.commander) rows.push(POD_ROW.commander)
  // The two lines of the mana are one part.
  const gaps = rows.length - (plan.manaLines === 2 ? 2 : 1)
  const marks = plan.marks * POD_ROW.marks[by]
  return rows.reduce((sum, row) => sum + row[by], gaps * POD_GAP_PX + marks + POD_EDGE_PX + 2 * POD_PAD_PX)
}

describe('the parts of a pod column', () => {
  it.each<[string, PodInput, Partial<PodPlan>]>([
    [
      'not measured: every part',
      { height: null, commander: true },
      { tier: 'full', manaLines: 2, commander: true, list: true },
    ],
    ['your own at 1400x900', { height: 456 }, { tier: 'full', manaLines: 2, list: true, names: false }],
    [
      'an opponent at 1400x900',
      { height: 212, commander: true },
      { tier: 'full', manaLines: 1, commander: false, list: true },
    ],
    [
      'the least of an opponent',
      { height: POD_PICTURES_PX, commander: true },
      { tier: 'full', marks: 1, list: true },
    ],
    ['the least of your own', { height: POD_SNUG_PX }, { tier: 'full', marks: 1, list: true }],
    [
      'the least the split leaves',
      { height: POD_CRAMPED_PX },
      { tier: 'full', manaLines: 1, marks: 0, list: false, names: true },
    ],
    [
      'the same under a finger',
      { height: POD_CRAMPED_COARSE_PX, coarse: true },
      { tier: 'full', marks: 0, list: false },
    ],
    ["a boss's side", { height: 120 }, { tier: 'slim', chipsRow: true, oneRow: false }],
    ['a phone on its side', { height: 80 }, { tier: 'slim', chipsRow: false, names: false, oneRow: false }],
    [
      'the least with a row of zones',
      { height: POD_SLIM_PX.fine },
      { tier: 'slim', chipsRow: false, oneRow: false },
    ],
    [
      'the same under a finger',
      { height: POD_SLIM_PX.coarse, coarse: true },
      { tier: 'slim', chipsRow: false, oneRow: false },
    ],
    ['a boss on a phone on its side', { height: 48 }, { tier: 'slim', chipsRow: false, oneRow: true }],
    [
      'a finger just under it',
      { height: POD_SLIM_PX.coarse - 1, coarse: true },
      { tier: 'slim', oneRow: true },
    ],
  ])('%s', (_, input, plan) => {
    expect(planPod(input)).toMatchObject(plan)
  })

  it.each(POINTERS)('fit the column at every height (finger: %s)', (coarse) => {
    for (const height of HEIGHTS)
      for (const commander of [false, true])
        for (const cards of [0, 1, 3, 80]) {
          const plan = planPod({ height, coarse, commander, cards })
          if (plan.tier === 'full')
            expect([height, taken(plan, coarse) <= height + 4]).toEqual([height, true])
        }
  })

  it.each(POINTERS)(
    'come one after the other as the column grows, and none goes again (finger: %s)',
    (coarse) => {
      for (const commander of [false, true]) {
        const parts = HEIGHTS.map((height) => planPod({ height, coarse, commander }))
        const worth = (plan: PodPlan): number[] => [
          Number(plan.tier === 'full'),
          Number(plan.list),
          Number(plan.commander),
          plan.manaLines,
        ]
        parts.slice(1).forEach((plan, at) => {
          const before = worth(parts[at] ?? plan)
          worth(plan).forEach((value, part) => expect(value).toBeGreaterThanOrEqual(before[part] ?? 0))
        })
      }
    },
  )

  it('give the marks what a short list leaves, and never less than beside a long one', () => {
    for (const height of HEIGHTS) {
      const marks = [0, 1, 2, 5, 80].map((cards) => planPod({ height, cards }).marks)
      expect(marks).toEqual(marks.toSorted((a, b) => b - a))
    }
    expect(planPod({ height: 456, cards: 0 }).marks).toBeGreaterThan(
      planPod({ height: 456, cards: 80 }).marks,
    )
  })

  it('plan a pod with a note as one that is as much lower', () => {
    for (const height of HEIGHTS)
      expect(planPod({ height, note: true })).toEqual(
        planPod({ height: Math.max(0, height - POD_NOTE_PX - POD_GAP_PX) }),
      )
  })
})
