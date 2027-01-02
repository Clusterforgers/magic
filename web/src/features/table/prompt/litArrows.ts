/**
 * The arrow keys among what a question lights: each goes to the nearest lit thing that way, over the cards the question
 * does not take and from board to board, and Home and End go to the first and the last of one board (`docs/ui-design.md`, Keys).
 */

/** Where a thing stands in the window. */
export type Box = Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom'>

const middle = (box: Box): { x: number; y: number } => ({
  x: (box.left + box.right) / 2,
  y: (box.top + box.bottom) / 2,
})

/** The unit step of each arrow. */
const WAYS: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
}

/**
 * The index in `boxes` of what the arrow `key` goes to from `from`, or null where nothing stands that way. Left and right
 * follow the line to its end and only then go to the nearest beyond it; up and down go to the next line, to what stands
 * closest above or below. So the arrows alone reach everything.
 */
export function nearestThatWay(boxes: readonly Box[], from: number, key: string): number | null {
  const way = WAYS[key]
  const here = boxes[from]
  if (way === undefined || here === undefined) return null
  const at = middle(here)
  const half = (here.bottom - here.top) / 2
  const ahead = boxes
    .map((box, index) => {
      const to = middle(box)
      const [x, y] = [to.x - at.x, to.y - at.y]
      return way[1] === 0
        ? { index, on: x * way[0], off: Math.abs(y) }
        : { index, on: y * way[1], off: Math.abs(x) }
    })
    // What stands half a card lower is beside this one, not below it.
    .filter(({ on }) => on > (way[1] === 0 ? 1 : half))
  const next = Math.min(...ahead.map(({ on }) => on))
  const line = ahead.filter(({ on, off }) => (way[1] === 0 ? off <= half : on <= next + half))
  const [best] =
    way[1] === 0
      ? [...line.sort((a, b) => a.on - b.on), ...ahead.sort((a, b) => a.on + a.off - b.on - b.off)]
      : line.sort((a, b) => a.off - b.off)
  return best?.index ?? null
}

const boardOf = (card: HTMLElement): Element | null => card.closest('section[data-seat], [data-area]')

/** What `key` goes to from `at` among the `lit`: the nearest that way, or the first or last of its board; `at` itself where there is none. */
export function litStep(lit: readonly HTMLElement[], at: HTMLElement, key: string): HTMLElement | null {
  const from = lit.indexOf(at)
  if (from < 0) return null
  if (key === 'Home' || key === 'End') {
    const board = lit.filter((card) => boardOf(card) === boardOf(at))
    return (key === 'Home' ? board[0] : board.at(-1)) ?? at
  }
  if (WAYS[key] === undefined) return null
  const to = nearestThatWay(
    lit.map((card) => card.getBoundingClientRect()),
    from,
    key,
  )
  return to === null ? at : (lit[to] ?? at)
}
