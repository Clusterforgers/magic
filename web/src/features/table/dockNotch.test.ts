// Goal: the corner the controls dock lies over is measured from your board's content box, a choice window stands on it, and every fit of lanes with that notch keeps each band that reaches into it beside the dock, across board sizes, counts and notches.
import { describe, expect, it } from 'vitest'
import { NOTCH_GAP_PX, STAND_LEAST, dockLift, dockStand, notchOf, withNotch } from './dockNotch'
import { LANE_LIMITS, fitLanes } from './laneFit'
import type { LaneCounts } from './laneFit'

const zone = { left: 200, top: 300, right: 1200, bottom: 600 }
const padding = { right: 4, bottom: 4 }

describe('notchOf', () => {
  it.each([
    [
      { left: 800, top: 540, right: 1280, bottom: 720 },
      { width: 396 + NOTCH_GAP_PX, height: 56 + NOTCH_GAP_PX },
    ],
    [{ left: 900, top: 650, right: 1280, bottom: 720 }, null],
    [{ left: 1300, top: 400, right: 1400, bottom: 720 }, null],
  ])('the dock at %o covers %o', (body, notch) => {
    expect(notchOf(zone, padding, body)).toEqual(notch)
  })

  it('leaves a box without a notch as it is', () => {
    const box = { width: 900, height: 200 }
    expect(withNotch(box, null)).toBe(box)
    expect(withNotch(null, { width: 10, height: 10 })).toBeNull()
  })
})

const span = (lanes: readonly { span: number }[]): number =>
  lanes.reduce((sum, lane) => sum + lane.span, 0) + LANE_LIMITS.laneGap * (lanes.length - 1)

describe('fitLanes with a notch', () => {
  const COUNTS: LaneCounts[] = [
    { lands: 7, creatures: 4, other: 3 },
    { lands: 12, creatures: 9, other: 6 },
    { lands: 3, creatures: 14, other: 1 },
  ]
  const BOXES = [
    { width: 900, height: 170 },
    { width: 1100, height: 240 },
    { width: 700, height: 300 },
  ]
  const NOTCHES = [
    { width: 300, height: 60 },
    { width: 480, height: 90 },
  ]
  it('keeps every band that reaches into the notch beside it', () => {
    for (const counts of COUNTS)
      for (const box of BOXES)
        for (const notch of NOTCHES) {
          const fit = fitLanes({ ...box, notch }, counts, 'near')
          if (fit.scrolls) continue
          let top = 0
          for (const band of fit.bands) {
            if (top + band.height > box.height - notch.height) {
              expect(
                span(band.lanes),
                `${JSON.stringify(counts)} in ${box.width}x${box.height}`,
              ).toBeLessThanOrEqual(box.width - notch.width)
            }
            top += band.height + LANE_LIMITS.bandGap
          }
          // The notch only ever costs card size.
          expect(fit.cardWidth).toBeLessThanOrEqual(fitLanes(box, counts, 'near').cardWidth)
        }
  })
})

describe('dockLift', () => {
  it.each([400, 475, 600].flatMap((floor) => [-60, -1, 0, 1, 33, 120].map((over) => [floor, over] as const)))(
    'a window standing on %i px is clear of a dock %i px higher, and stays where it is under none',
    (floor, over) => {
      const lift = dockLift(floor, floor - over)
      expect(lift).toBe(over > 0 ? over + NOTCH_GAP_PX : 0)
    },
  )
})

describe('dockStand', () => {
  const stands = [245, 300, 420, 700].flatMap((height) =>
    [844, 640, 1280].flatMap((width) => [-40, 0, 60, 107, 180].map((over) => [width, height, over] as const)),
  )
  it.each(stands)('a window in a %i x %i table with the dock %i px over its foot', (width, height, over) => {
    const host = { left: 0, top: 40, right: width, bottom: 40 + height }
    const dock = { left: width - 288, top: host.bottom - over, right: width, bottom: host.bottom + 100 }
    const stand = dockStand(host, dock)
    // It covers nothing of the dock: it ends above it or left of it, never both, and moves only where they meet.
    const clear = host.bottom - stand.bottom <= dock.top || host.right - stand.right <= dock.left
    expect(clear).toBe(true)
    expect(stand.bottom === 0 || stand.right === 0).toBe(true)
    if (over <= 0) expect(stand).toEqual({ bottom: 0, right: 0 })
    // Beside the dock only where little is left over it, and only with the width a window needs.
    if (stand.right > 0) {
      expect(height - over - NOTCH_GAP_PX).toBeLessThan(STAND_LEAST.height)
      expect(width - stand.right).toBeGreaterThanOrEqual(STAND_LEAST.width)
    }
  })
})
