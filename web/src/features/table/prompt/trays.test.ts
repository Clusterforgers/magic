/** Goal: trays keep one size however their cards are split, stand side by side or one under the other whichever draws the cards larger, never pass the width of the window's room, keep a readable card where the room is small, and their answers say what they do for every split. */
import { describe, expect, it } from 'vitest'
import type { OverlayRoom } from './overlayLayout'
import { aloneCardPx, splitWords, trayLayout, trayPx, trayWords } from './trays'

const ROOMS: Record<string, OverlayRoom> = {
  '1400x900': { width: 1120, height: 680, phone: false },
  '1280x720': { width: 1000, height: 540, phone: false },
  '1097x617': { width: 1020, height: 440, phone: false },
  '844x390': { width: 820, height: 236, phone: false },
  '390x844': { width: 370, height: 470, phone: true },
}
const COUNTS = [1, 2, 3, 4, 5, 6, 8, 10]
const rows = Object.keys(ROOMS).flatMap((room) => COUNTS.map((count) => [room, count] as const))

describe('trayLayout', () => {
  it.each(rows)(
    'at %s fits %i cards within the room, in one row where the card is above its least',
    (name, count) => {
      const room = ROOMS[name]!
      const layout = trayLayout(room, count, 2, { places: true, moves: !room.phone })
      expect(layout.width).toBeLessThanOrEqual(room.width)
      expect(layout.card).toBeGreaterThanOrEqual(room.phone ? 60 : 72)
      const least = room.phone ? 60 : 72
      if (layout.card > least) {
        // Every split of the cards fits the width the trays keep.
        for (let first = 0; first <= count; first++) {
          const [a, b] = [trayPx(first, layout.card), trayPx(count - first, layout.card)]
          expect(layout.stacked ? Math.max(a, b) : a + b + 8).toBeLessThanOrEqual(layout.width + 1)
        }
      }
    },
  )

  it.each([2, 3, 4, 5])('stacks %i cards on a phone and sets them side by side in a wide window', (count) => {
    expect(trayLayout(ROOMS['390x844']!, count, 2).stacked).toBe(true)
    expect(trayLayout(ROOMS['1400x900']!, count, 2).stacked).toBe(false)
  })

  it('draws cards no smaller in a larger room', () => {
    for (const count of COUNTS) {
      expect(trayLayout(ROOMS['1400x900']!, count, 2).card).toBeGreaterThanOrEqual(
        trayLayout(ROOMS['1097x617']!, count, 2).card,
      )
    }
  })
})

describe('aloneCardPx', () => {
  it.each(Object.entries(ROOMS))('draws a lone card large at %s and inside its room', (_name, room) => {
    const card = aloneCardPx(room)
    expect(card).toBeGreaterThanOrEqual(room.height < 300 ? 72 : 150)
    expect(card * 1.4).toBeLessThan(room.height)
  })
})

describe('the words', () => {
  it.each([
    [0, 1, 'Keep it on top'],
    [0, 3, 'Keep all 3 on top'],
    [1, 3, 'Put 1 on the bottom'],
    [2, 3, 'Put 2 on the bottom'],
    [3, 3, 'Put all 3 on the bottom'],
  ])('%i of %i away: %s', (away, total, words) => {
    expect(splitWords(away, total, 'on the bottom')).toBe(words)
  })

  it.each([
    [0, 'On top: no cards'],
    [1, 'On top: 1 card'],
    [4, 'On top: 4 cards'],
  ])('a tray of %i', (count, words) => {
    expect(trayWords('On top', count)).toBe(words)
  })
})
