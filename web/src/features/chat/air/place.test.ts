//! Goal: whatever stands beside a name, what is drawn over it meets none of it and stays inside the pod.
import { describe, expect, it } from 'vitest'
import { barRoom, EDGE_PX, LEAST_PX, LINE_PX, nameRoom } from './place'
import type { Box, Room } from './place'

const box = (left: number, top: number, width: number, height: number): Box => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
})
const boxOf = (room: Room): Box => box(room.left, room.top, room.width, room.lines * LINE_PX + EDGE_PX)
const overlap = (a: Box, b: Box): boolean =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

/** Numbers of a fixed sequence, so a failure is the same on every run. */
function sequence(seed: number): (below: number) => number {
  let state = seed
  return (below) => {
    state = (state * 1103515245 + 12345) % 2147483648
    return Math.floor((state / 2147483648) * below)
  }
}

describe('the room over a name', () => {
  const pod = box(10, 50, 370, 120)
  const plate = box(16, 62, 60, 24)
  const cases: [string, Box[], Pick<Room, 'lines' | 'width'> | null][] = [
    ['nothing beside it', [], { lines: 2, width: 360 }],
    ['a life total far to the right', [box(320, 60, 40, 30)], { lines: 2, width: 300 }],
    ['chips right under the name', [box(16, 88, 200, 20)], { lines: 1, width: 360 }],
    [
      'chips under it and the life beside it',
      [box(16, 88, 200, 20), box(200, 60, 40, 30)],
      { lines: 1, width: 180 },
    ],
    ['figures right after the name', [box(60, 60, 40, 30)], null],
  ]
  it.each(cases)('%s', (_name, marks, expected) => {
    const room = nameRoom(plate, marks, pod)
    expect(room === null ? null : { lines: room.lines, width: room.width }).toEqual(expected)
  })

  it('meets no mark and never leaves the pod, over many pods', () => {
    for (let seed = 1; seed <= 400; seed += 1) {
      const next = sequence(seed)
      const wide = box(next(50), next(50), 80 + next(700), 40 + next(120))
      const name = box(wide.left + 4, wide.top + 6, 30 + next(80), 20 + next(8))
      const marks = Array.from({ length: next(8) }, () =>
        box(wide.left + next(700), wide.top + next(120), 8 + next(80), 8 + next(40)),
      ).filter((mark) => !overlap(mark, name))
      const room = nameRoom(name, marks, wide)
      if (room === null) continue
      expect(room.width).toBeGreaterThanOrEqual(LEAST_PX)
      expect(boxOf(room).right).toBeLessThanOrEqual(wide.right)
      for (const mark of marks) expect(overlap(boxOf(room), mark), `seed ${seed}`).toBe(false)
    }
  })
})

describe('the free stretch of the bar', () => {
  const bar = box(0, 0, 1000, 44)
  it.each<[string, Box[], number, [number, number] | null]>([
    ['an empty bar', [], 100, [4, 992]],
    ['the widest of two', [box(100, 0, 300, 40), box(700, 0, 200, 40)], 100, [404, 292]],
    ['too narrow everywhere', [box(50, 0, 900, 40)], 100, null],
    ['marks without a width do not count', [box(500, 0, 0, 40)], 100, [4, 992]],
    ['marks over each other', [box(0, 0, 600, 40), box(100, 0, 50, 40)], 100, [604, 392]],
  ])('%s', (_name, marks, least, expected) => {
    const room = barRoom(bar, marks, least)
    expect(room === null ? null : [room.left, room.width]).toEqual(expected)
  })
})
