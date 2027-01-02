import { useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'

/** The free space (px) between what stands on the strip and the dock that lies over its end. */
const GAP_PX = 8

type Box = Pick<DOMRect, 'left' | 'right' | 'top' | 'bottom'>

/**
 * How much (px) of the strip's end lies under the dock: a dock that needs more height than the hand's row grows upward,
 * in a very low window past your board and over the strip. Nothing while the two do not meet.
 */
export function underDock(strip: Box, dock: Box): number {
  const meet = dock.top < strip.bottom && dock.bottom > strip.top && dock.left < strip.right
  return meet ? Math.max(0, Math.ceil(strip.right - dock.left) + GAP_PX) : 0
}

/** A strip this wide (px) keeps the room it once gave the dock; a narrower one needs all it can get back. */
export const KEEPS_FROM_PX = 800

/** The room of a strip `width` wide after a measure: while it is `kept`, a wide strip only ever gives more. */
export const roomAfter = (before: number, measured: number, width: number, kept: boolean): number =>
  kept && width >= KEEPS_FROM_PX ? Math.max(before, measured) : measured

/**
 * The room (px) the strip `ref` leaves free at its end for the dock over it, measured as either changes its size. The dock
 * grows with each question and shrinks with each answer: while `kept` (a stack stands) the chips do not go to and fro.
 */
export function useUnderDock(ref: RefObject<HTMLElement | null>, kept: boolean): number {
  const [room, setRoom] = useState(0)
  useLayoutEffect(() => {
    const strip = ref.current
    if (strip === null || typeof ResizeObserver === 'undefined') return undefined
    let seen: Element | null = null
    const measure = (): void => {
      // Turning a phone draws another dock.
      const dock = strip.ownerDocument.querySelector('[data-region="controls"] [data-slot="dock-body"]')
      if (dock !== seen) {
        if (seen !== null) observer.unobserve(seen)
        if (dock !== null) observer.observe(dock)
        seen = dock
      }
      const box = strip.getBoundingClientRect()
      const measured = dock === null ? 0 : underDock(box, dock.getBoundingClientRect())
      setRoom((before) => roomAfter(before, measured, box.width, kept))
    }
    const observer = new ResizeObserver(measure)
    observer.observe(strip)
    measure()
    return () => observer.disconnect()
  }, [ref, kept])
  return room
}
