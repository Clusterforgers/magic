/** A finger held still on an element: how a phone asks to read a card without playing or choosing it. */
import { useEffect, useMemo, useRef } from 'react'
import type { MouseEvent, PointerEvent } from 'react'

/** How long a finger rests on a card before it counts as held. */
export const HOLD_MS = 500
/** How far a finger may drift while it holds; further is a scroll or a drag. */
export const HOLD_DRIFT_PX = 10
/** How long after a hold the click of the lifted finger is swallowed. */
const SWALLOW_MS = 800

/** The events of a hold; spread them on the element. */
export interface HoldHandlers {
  onPointerDown(event: PointerEvent<HTMLElement>): void
  onPointerMove(event: PointerEvent<HTMLElement>): void
  onPointerUp(): void
  onPointerCancel(): void
  onContextMenu(event: MouseEvent<HTMLElement>): void
  onClickCapture(event: MouseEvent<HTMLElement>): void
}

/**
 * Calls `onHold` once a finger (never a mouse or a pen) has rested on the element for `HOLD_MS`, and swallows the click
 * that ends the hold, so a card held to be read is neither played nor chosen.
 */
export function useFingerHold(onHold: (element: HTMLElement) => void): HoldHandlers {
  const latest = useRef(onHold)
  useEffect(() => {
    latest.current = onHold
  })
  const timer = useRef<number | undefined>(undefined)
  useEffect(() => () => window.clearTimeout(timer.current), [])
  const start = useRef({ x: 0, y: 0 })
  const touching = useRef(false)
  const held = useRef(false)
  return useMemo(() => {
    const cancel = (): void => {
      window.clearTimeout(timer.current)
      touching.current = false
    }
    return {
      onPointerDown(event) {
        cancel()
        held.current = false
        if (event.pointerType !== 'touch') return
        touching.current = true
        const element = event.currentTarget
        start.current = { x: event.clientX, y: event.clientY }
        timer.current = window.setTimeout(() => {
          held.current = true
          window.setTimeout(() => {
            held.current = false
          }, SWALLOW_MS)
          latest.current(element)
        }, HOLD_MS)
      },
      onPointerMove(event) {
        if (Math.hypot(event.clientX - start.current.x, event.clientY - start.current.y) > HOLD_DRIFT_PX)
          cancel()
      },
      onPointerUp: cancel,
      onPointerCancel: cancel,
      // The browser's own long-press menu (a picture to save) stays closed under a finger; a right click keeps it.
      onContextMenu(event) {
        if (touching.current || held.current) event.preventDefault()
      },
      onClickCapture(event) {
        if (!held.current) return
        held.current = false
        event.preventDefault()
        event.stopPropagation()
      },
    }
  }, [])
}
