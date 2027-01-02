// Goal: the strip gives up exactly the end that a grown dock lies over, and nothing while the dock stays below it, beside it or is not there; over a stack a wide strip keeps what it once gave, so a question and its answer move no chip.
import { describe, expect, it } from 'vitest'
import { KEEPS_FROM_PX, roomAfter, underDock } from './stripRoom'

const strip = { left: 184, right: 836, top: 250, bottom: 286 }

describe('the end of the strip under the dock', () => {
  it.each([
    ['a dock as high as the hand touches the strip', { left: 556, right: 844, top: 286, bottom: 390 }, 0],
    ['a dock grown over the strip', { left: 556, right: 844, top: 242, bottom: 390 }, 288],
    ['a dock grown over a part of its height', { left: 556, right: 844, top: 280, bottom: 390 }, 288],
    ['a dock beside the strip', { left: 840, right: 1000, top: 200, bottom: 390 }, 0],
    ['a dock without a box', { left: 0, right: 0, top: 0, bottom: 0 }, 0],
    ['a dock over all of it', { left: 100, right: 844, top: 200, bottom: 390 }, 744],
  ])('%s', (_, dock, room) => {
    expect(underDock(strip, dock)).toBe(room)
  })
})

describe('the room while questions come and go', () => {
  const asked = [0, 224, 0, 180, 300, 0]
  it.each([
    ['a wide strip over a stack gives more, never less', KEEPS_FROM_PX, true, [0, 224, 224, 224, 300, 300]],
    ['a narrow strip over a stack takes it back', KEEPS_FROM_PX - 1, true, asked],
    ['a wide strip without a stack takes it back', KEEPS_FROM_PX, false, asked],
  ])('%s', (_, width, kept, rooms) => {
    let room = 0
    expect(asked.map((measured) => (room = roomAfter(room, measured, width, kept)))).toEqual(rooms)
  })
})
