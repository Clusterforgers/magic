/** Where a bubble or a reaction may stand on the table: only on its speaker's own name, never on a figure. Pure. */

/** A rectangle in the window, in px. */
export interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

/** The room a speaker's words get. */
export interface Room {
  left: number
  top: number
  width: number
  /** How many lines of text fit: one or two. */
  lines: 1 | 2
}

/** The height of a line of a bubble, in px. */
export const LINE_PX = 16

/** The height of a bubble's edges, in px. */
export const EDGE_PX = 6

/** The widest a bubble gets, in px. */
export const BUBBLE_PX = 320

/** A bubble narrower than this takes one line less if that is wider. */
const EASY_PX = 120

/** No room at all below this. */
export const LEAST_PX = 56

/** Kept free before the next mark. */
const GAP_PX = 4

const meets = (box: Box, top: number, bottom: number): boolean => box.top < bottom && box.bottom > top

function room(plate: Box, marks: readonly Box[], pod: Box, lines: 1 | 2): Room {
  const height = lines * LINE_PX + EDGE_PX
  const top = Math.round((plate.top + plate.bottom - height) / 2)
  let right = pod.right
  for (const mark of marks) {
    if (!meets(mark, top, top + height)) continue
    // What stands under the name itself leaves no room for a bubble this high.
    if (mark.left < plate.left + GAP_PX && mark.right > plate.left) right = plate.left
    else if (mark.left > plate.left) right = Math.min(right, mark.left)
  }
  return { left: plate.left, top, width: Math.max(0, right - GAP_PX - plate.left), lines }
}

/**
 * The room over the name `plate` of a pod up to the first of `marks` beside it: two lines where they leave a wide one,
 * else one; null when neither is wide enough to say anything.
 */
export function nameRoom(plate: Box, marks: readonly Box[], pod: Box): Room | null {
  const two = room(plate, marks, pod, 2)
  if (two.width >= EASY_PX) return two
  const one = room(plate, marks, pod, 1)
  const best = one.width > two.width ? one : two
  return best.width >= LEAST_PX ? best : null
}

/** The widest free stretch of the bar between `marks`, for those who have no pod; null when none is `least` wide. */
export function barRoom(bar: Box, marks: readonly Box[], least: number): Room | null {
  let at = bar.left + GAP_PX
  let best = { left: at, width: 0 }
  const consider = (left: number, right: number): void => {
    if (right - left > best.width) best = { left, width: right - left }
  }
  for (const mark of [...marks].sort((a, b) => a.left - b.left)) {
    if (mark.right <= mark.left) continue
    consider(at, mark.left - GAP_PX)
    at = Math.max(at, mark.right + GAP_PX)
  }
  consider(at, bar.right - GAP_PX)
  if (best.width < least) return null
  const lines = bar.bottom - bar.top >= 2 * LINE_PX + EDGE_PX ? 2 : 1
  const height = lines * LINE_PX + EDGE_PX
  return { ...best, top: Math.round((bar.top + bar.bottom - height) / 2), lines }
}
