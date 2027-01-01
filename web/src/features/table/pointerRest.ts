/**
 * Whether the mouse moved since its last press. A box that closes on a press leaves the pointer over whatever lay under
 * it, and the browser reports an enter there: nobody looked at that card, so its preview waits for a real move. A finger
 * leaves the browser's own mouse where it touched, so a box that opens under a tap reports the same enter.
 */

/** How far the pointer goes before it counts as moved, in px. */
const MOVED = 4

let press: { x: number; y: number } | null = null
let finger = false
let key = false
let pressed = false

if (typeof window !== 'undefined') {
  // On the window: a press or key that only closes a card being read goes no further (`useReading.ts`).
  window.addEventListener(
    'pointerdown',
    (event) => {
      const { clientX: x, clientY: y } = event
      finger = event.pointerType === 'touch'
      key = false
      // A press made by a program or a screen reader has no place, 0 by 0.
      press = event.pointerType !== 'pen' && (x !== 0 || y !== 0) ? { x, y } : null
      pressed = finger || press !== null
    },
    true,
  )
  window.addEventListener(
    'keydown',
    () => {
      finger = false
      key = true
      pressed = false
    },
    true,
  )
}

/** Whether the last thing pressed was the screen, by a finger: the focus it leaves behind is no wish to read a card. */
export const pressedByFinger = (): boolean => finger

/** Whether the last thing pressed was the screen, by a finger or the mouse: a focus that comes after it, or comes back, asks for nothing. */
export const pressedByPointer = (): boolean => pressed

/** Whether the last thing pressed was a key: the player goes on from where the focus was. */
export const pressedByKey = (): boolean => key

const movedFrom = (from: { x: number; y: number }, event: PointerEvent): boolean =>
  Math.hypot(event.clientX - from.x, event.clientY - from.y) >= MOVED

/**
 * Calls `then` for a pointer that entered `element`: at once when it moved there, else when it first moves on inside of
 * it. Returns what calls it off.
 */
export function onceMoved(element: Element, event: PointerEvent, then: () => void): () => void {
  const from = press
  if (from === null || movedFrom(from, event)) {
    then()
    return () => undefined
  }
  const stop = (): void => {
    document.removeEventListener('pointermove', onMove, true)
    element.removeEventListener('pointerleave', stop)
  }
  const onMove = (move: PointerEvent): void => {
    if (!movedFrom(from, move)) return
    stop()
    if (move.target instanceof Node && element.contains(move.target)) then()
  }
  document.addEventListener('pointermove', onMove, true)
  element.addEventListener('pointerleave', stop)
  return stop
}
