// Goal: the strip gives up exactly the end that a grown dock lies over, and nothing while the dock stays below it, beside it or is not there.
import { describe, expect, it } from 'vitest'
import { underDock } from './stripRoom'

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
