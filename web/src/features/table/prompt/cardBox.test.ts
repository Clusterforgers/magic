// Goal: a question of an announcement opens at its card and no other does, and the box goes over a hand card, beside a permanent, inside the window at every size, and off the card and the pass buttons wherever there is room.
import { describe, expect, it } from 'vitest'
import { askedAtCard, boxPlace } from './cardBox'
import type { Rect } from './cardBox'

const rect = (left: number, top: number, width: number, height: number): Rect => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
})
const overlaps = (a: Rect, b: Rect): boolean =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

describe('a question at its card', () => {
  it.each([
    ['ChooseOption', { can_cancel: true }, true],
    ['ChooseCosts', { can_cancel: true }, true],
    ['ChooseMode', { can_cancel: true }, true],
    ['ChooseNumber', { can_cancel: true }, true],
    // Asked while something resolves.
    ['ChooseMode', { can_cancel: false }, false],
    ['ChooseOption', {}, false],
    // Answered on the table.
    ['ChooseTargets', { can_cancel: true }, false],
    ['PayMana', { can_cancel: true }, false],
    ['ChooseMode', null, false],
  ])('%s with %o: %s', (kind, options, at) => {
    expect(askedAtCard(kind, options)).toBe(at)
  })
})

describe('the place of the box', () => {
  const VIEWS = [
    { width: 1400, height: 900 },
    { width: 1280, height: 720 },
    { width: 1024, height: 700 },
  ]
  const SIZES = [
    { width: 352, height: 130 },
    { width: 352, height: 320 },
  ]
  const cases = VIEWS.flatMap((view) => SIZES.map((size) => [view, size] as const))

  it.each(cases)('in %o a box of %o covers no card and no pass button', (view, size) => {
    const pass = rect(view.width - 330, view.height - 140, 320, 130)
    for (let x = 0; x <= view.width - 100; x += 60) {
      for (const top of [20, view.height * 0.3, view.height * 0.55, view.height - 130]) {
        const card = rect(x, top, 90, 126)
        // The pass buttons keep their corner: no card lies there.
        if (overlaps(card, pass)) continue
        const { left, top: at } = boxPlace(card, size, view, [pass])
        const box = rect(left, at, size.width, size.height)
        expect(box.left).toBeGreaterThanOrEqual(8)
        expect(box.top).toBeGreaterThanOrEqual(8)
        expect(box.right).toBeLessThanOrEqual(view.width - 8)
        expect(box.bottom).toBeLessThanOrEqual(view.height - 8)
        expect([x, top, overlaps(box, card), overlaps(box, pass)]).toEqual([x, top, false, false])
      }
    }
  })

  it('stands over a hand card and right of a permanent', () => {
    const view = { width: 1400, height: 900 }
    const size = { width: 352, height: 200 }
    const hand = boxPlace(rect(600, 760, 100, 140), size, view)
    expect(hand).toEqual({ left: 474, top: 552 })
    // The pass buttons reach under its middle: it keeps above the hand, flush with the card's right edge.
    const pass = rect(720, 740, 330, 150)
    expect(boxPlace(rect(600, 760, 100, 140), size, view, [pass])).toEqual({ left: 348, top: 552 })
    expect(boxPlace(rect(300, 450, 100, 140), size, view).left).toBe(408)
  })
})
