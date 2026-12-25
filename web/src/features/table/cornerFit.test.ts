// Goal: the corner of a seat's pod draws its pictures in one row, the widest of 44 to 74 px that fits the pod's width and the room under the pod's fixed rows, and chips where the least does not fit; the pod's rows (roomy, snug, tight, cramped) and that room follow from the height of its column alone, a growing column never takes a row away and steps a picture down by 4 px at most, a note keeps its room, and a cramped pod fits the least column the split leaves.
import { describe, expect, it } from 'vitest'
import {
  CORNER_GAP_PX,
  CORNER_MAX_PX,
  CORNER_MIN_PX,
  CORNER_SNUG_PX,
  POD_NOTE_PX,
  CORNER_ROOM_PX,
  PARTNER_HEAD_PX,
  POD_CRAMPED_PX,
  POD_PICTURES_PX,
  POD_ROW,
  cornerRoom,
  pictureHeight,
  planCorner,
  planPod,
} from './cornerFit'
import type { CornerPlan, PodTier } from './cornerFit'
import { POD_COLUMN_PX } from './layout'

describe('the pictures', () => {
  it('keep the card shape of 5 to 7', () => {
    expect([44, 48, 74, 92].map(pictureHeight)).toEqual([62, 67, 104, 129])
  })

  it('lie inside the pod column, its width less the padding of both sides, where two of the widest fill a row', () => {
    expect(CORNER_ROOM_PX).toBe(POD_COLUMN_PX - 16)
    expect(CORNER_MAX_PX).toBe(74)
    expect(2 * CORNER_MAX_PX + CORNER_GAP_PX).toBe(CORNER_ROOM_PX)
  })
})

describe('planning the corner', () => {
  const plan = (input: Parameters<typeof planCorner>[0]): CornerPlan | null => planCorner(input)

  it.each<[string, Parameters<typeof planCorner>[0], CornerPlan | null]>([
    [
      'three slots in 85 px: one row of 48 px pictures, as wide as the pod allows',
      { slots: 3, width: 152, height: 85 },
      { columns: 3, width: 48, height: 67 },
    ],
    [
      'three slots on a tall column: still one row, never a second',
      { slots: 3, width: 152, height: 400 },
      { columns: 3, width: 48, height: 67 },
    ],
    [
      'three slots with no height measured: the least picture, since the fit cannot be checked',
      { slots: 3, width: 152, height: null },
      { columns: 3, width: 44, height: 62 },
    ],
    [
      'two slots on a tall column: side by side at the widest',
      { slots: 2, width: 152, height: 262 },
      { columns: 2, width: 74, height: 104 },
    ],
    [
      'two slots in a column of 100 px: as high as the room allows',
      { slots: 2, width: 152, height: 100 },
      { columns: 2, width: 71, height: 99 },
    ],
    [
      'three slots with a partner pair: the second head takes 16 px of the height',
      { slots: 3, width: 152, height: 85, extra: PARTNER_HEAD_PX },
      { columns: 3, width: 48, height: 67 },
    ],
    [
      'three slots with a partner pair in 80 px: the picture gives way to the head',
      { slots: 3, width: 152, height: 80, extra: PARTNER_HEAD_PX },
      { columns: 3, width: 45, height: 63 },
    ],
    ['three slots in 57 px: the least picture does not fit', { slots: 3, width: 152, height: 57 }, null],
    ['no slot', { slots: 0, width: 152, height: 200 }, null],
    ['a pod narrower than the least picture', { slots: 3, width: 40, height: 200 }, null],
  ])('draws %s', (_name, input, expected) => {
    expect(plan(input)).toEqual(expected)
  })

  // The switch to chips is as sharp as the least picture is high: a room of 61 px draws no picture and no card of 62 px.
  it.each<[string, number, number, number | null]>([
    ['a room of 61 px keeps the chips', 61, 0, null],
    ['a room of 62 px draws the least picture', 62, 0, 44],
    ['a partner pair in 77 px keeps the chips', 77, PARTNER_HEAD_PX, null],
    ['a partner pair in 78 px draws the least picture', 78, PARTNER_HEAD_PX, 44],
  ])('%s', (_name, height, extra, picture) => {
    expect(plan({ slots: 3, width: 152, height, extra })?.width ?? null).toBe(picture)
  })

  it('never draws a picture outside its room, under 44 px or over 74, and never shrinks one when the room grows', () => {
    for (const slots of [2, 3]) {
      for (const extra of [0, PARTNER_HEAD_PX]) {
        let last = 0
        for (let height = 0; height <= 400; height += 3) {
          const found = plan({ slots, width: CORNER_ROOM_PX, height, extra })
          const width = found?.width ?? 0
          expect(width).toBeGreaterThanOrEqual(last)
          last = width
          if (found === null) continue
          expect(found.width).toBeGreaterThanOrEqual(CORNER_MIN_PX)
          expect(found.width).toBeLessThanOrEqual(CORNER_MAX_PX)
          expect(found.columns).toBe(slots)
          expect(found.height + extra).toBeLessThanOrEqual(height)
          expect(found.columns * found.width + (found.columns - 1) * CORNER_GAP_PX).toBeLessThanOrEqual(
            CORNER_ROOM_PX,
          )
        }
      }
    }
  })
})

describe('the rows of a pod', () => {
  it.each<[string, number | null, number, boolean, PodTier, number | null]>([
    ['a column not measured: the least pictures', null, 3, false, 'roomy', 44],
    ['the least column with pictures', 196, 3, false, 'tight', 44],
    ['a px under it: chips', 195, 3, false, 'cramped', null],
    ['a column of no height', 0, 3, false, 'slim', null],
    ['a tight column whose three pictures are as wide as the pod allows', 209, 3, false, 'tight', 48],
    ['the last tight column', 209, 2, false, 'tight', 48],
    ['the mana on two lines, the chips after the pool, from 210 px', 210, 3, false, 'snug', 44],
    ['the 240 px pod of a boss fight: the mana on two lines', 240, 2, false, 'snug', 44],
    ['the last snug column: two pictures no wider than three would be', 247, 2, false, 'snug', 48],
    ['the mana block from 248 px', 248, 3, false, 'roomy', 44],
    ['three slots as wide as the pod allows', 254, 3, false, 'roomy', 48],
    ['two slots fill the pod from 290 px', 290, 2, false, 'roomy', 74],
    ['a tall column', 600, 2, false, 'roomy', 74],
    ['under a finger a row of chips is 8 px higher: pictures from 204 px', 204, 3, true, 'tight', 44],
    ['a px under it under a finger', 203, 3, true, 'cramped', null],
    ['the last tight column under a finger', 217, 3, true, 'tight', 48],
    ['snug under a finger', 218, 3, true, 'snug', 44],
    ['roomy under a finger', 256, 3, true, 'roomy', 44],
  ])('are %s (%s px, %s slots)', (_name, height, slots, coarse, tier, picture) => {
    const plan = planPod({ height, slots, coarse })
    expect(plan.tier).toBe(tier)
    expect(plan.corner?.width ?? null).toBe(picture)
  })

  it('leave the corner the column less the fixed rows, gaps, edge and padding', () => {
    // Edge 2, padding 16, name 24, life 40, two gaps: 98; then the rows of chips and the gap over the corner.
    expect(cornerRoom(300, 'tight')).toBe(300 - 98 - POD_ROW.line - 8)
    // A snug pod's gaps are 6 px: 94 above its rows.
    expect(cornerRoom(300, 'snug')).toBe(300 - 94 - POD_ROW.sources - POD_ROW.line - 6)
    expect(cornerRoom(300, 'roomy')).toBe(300 - 98 - POD_ROW.sources - POD_ROW.pool - 8 - POD_ROW.line - 8)
    expect(cornerRoom(300, 'tight', true)).toBe(cornerRoom(300, 'tight') - 8)
    expect(cornerRoom(40, 'roomy')).toBe(0)
  })

  it.each<[string, number, boolean, boolean]>([
    ['a snug pod under 240 px: the chips follow the pool', 239, false, false],
    ["a snug pod from 240 px, boss mode's floor for yours: a row of their own", 240, false, true],
    ['the last snug column', 247, false, true],
    ['a roomy pod', 248, false, true],
    ['a tight pod', 205, false, false],
    ['a cramped pod', 160, false, false],
    ['a slim pod', 120, false, true],
    ['the lowest slim pod with a row under its zones', 94, false, true],
    ['a slim pod lower than that', 93, false, false],
    ['a slim pod under a finger', 110, true, true],
    ['a slim pod under a finger lower than that', 109, true, false],
    ['a snug pod under a finger, whose rows are higher', 247, true, false],
    ['a snug pod under a finger from 248 px', 248, true, true],
    ['a roomy pod under a finger', 256, true, true],
  ])(
    'give the chips a row of their own where the column holds it: %s (%s px)',
    (_name, height, coarse, row) => {
      expect(planPod({ height, slots: 3, coarse }).chipsRow).toBe(row)
    },
  )

  it('keep the room of a note: the pod plans as in a column 64 px lower', () => {
    for (const height of [150, 200, 260, 300, 340, 420]) {
      expect(planPod({ height, slots: 3, note: true })).toEqual(
        planPod({ height: height - POD_NOTE_PX - 8, slots: 3 }),
      )
    }
  })

  it('never take a row away as the column grows, and step a picture down by 4 px at most', () => {
    const rank: PodTier[] = ['slim', 'cramped', 'tight', 'snug', 'roomy']
    for (const slots of [2, 3]) {
      for (const extra of [0, PARTNER_HEAD_PX]) {
        for (const coarse of [false, true]) {
          let last = { tier: 0, width: 0 }
          for (let height = 0; height <= 700; height += 1) {
            const plan = planPod({ height, slots, extra, coarse })
            // The chips' row of a snug pod is a step of its own: it takes the pictures' room as a tier does.
            const now = {
              tier: rank.indexOf(plan.tier) * 2 + (plan.chipsRow ? 1 : 0),
              width: plan.corner?.width ?? 0,
            }
            expect(now.tier).toBeGreaterThanOrEqual(last.tier)
            expect(now.width).toBeGreaterThanOrEqual(now.tier === last.tier ? last.width : last.width - 4)
            expect(plan.corner === null).toBe(plan.tier === 'cramped' || plan.tier === 'slim')
            if (plan.tier !== 'roomy') expect(now.width).toBeLessThanOrEqual(CORNER_SNUG_PX)
            last = now
          }
          expect(last).toEqual({ tier: 9, width: slots === 2 ? CORNER_MAX_PX : 48 })
        }
      }
    }
  })

  it('draw pictures at the floor the split keeps for them, and fit a cramped pod in the least floor', () => {
    expect(planPod({ height: POD_PICTURES_PX, slots: 3 }).tier).toBe('tight')
    // Edge and padding, the name, life and chip rows, and the corner's chips with a cramped pod's 6 px gaps.
    const cramped = 2 + 16 + POD_ROW.name + POD_ROW.life + 2 * POD_ROW.line + 3 * 6
    expect(cramped).toBeLessThanOrEqual(POD_CRAMPED_PX)
  })
})
