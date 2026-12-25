/** Presses that end a look at a card: what is left of them reaches nothing under the pointer. */

/** How long after the press is let go its click may still come, in ms (a finger's comes late). */
const LATE_MS = 800

const stop = (event: Event): void => {
  event.preventDefault()
  event.stopImmediatePropagation()
}

/** The events that are the outcome of a press. */
const ENDS = ['click', 'auxclick', 'dblclick', 'contextmenu'] as const
/** The events of the press itself, and what a drag reads. */
const COURSE = ['pointerup', 'mousedown', 'mouseup', 'touchstart', 'touchmove', 'touchend'] as const
/** What a drag of the mouse reads. */
const DRAG = ['mousemove', 'dragstart'] as const

let release: (() => void) | null = null

function swallow(events: readonly string[]): void {
  release?.()
  let timer: number | undefined
  const done = (): void => {
    window.clearTimeout(timer)
    for (const name of events) window.removeEventListener(name, stop, true)
    window.removeEventListener('pointerdown', done, true)
    window.removeEventListener('pointerup', lifted, true)
    window.removeEventListener('pointercancel', lifted, true)
    release = null
  }
  const lifted = (): void => {
    // A mouse that is let go drags nothing more.
    for (const name of DRAG) window.removeEventListener(name, stop, true)
    window.clearTimeout(timer)
    timer = window.setTimeout(done, LATE_MS)
  }
  // Before the stops: the lift is heard even where it goes no further.
  window.addEventListener('pointerdown', done, true)
  window.addEventListener('pointerup', lifted, true)
  window.addEventListener('pointercancel', lifted, true)
  for (const name of events) window.addEventListener(name, stop, { capture: true, passive: false })
  release = done
}

/** A hold that opened a card: its click, and for a mouse the drag it could still become, do nothing. */
export const swallowEnd = (mouse: boolean): void => swallow(mouse ? [...ENDS, ...DRAG] : ENDS)

/** The press `down` closes something and does nothing else: neither it nor what follows from it reaches the page. */
export function swallowPress(down: PointerEvent): void {
  down.stopImmediatePropagation()
  swallow([...ENDS, ...COURSE, ...DRAG])
}

/** Forgets the press being swallowed, for tests that end between a press and its click. */
export const forgetSwallowed = (): void => release?.()
