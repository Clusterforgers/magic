/** A card held still, by a finger, a pen or the mouse's button: how a player asks to read it without playing or choosing it. */
import { useEffect, useMemo, useRef } from 'react'
import type { MouseEvent, PointerEvent } from 'react'
import { swallowEnd } from './swallow'

/** How long a press rests on a card before it counts as held. */
export const HOLD_MS = 500
/** How far the pointer may drift while it holds; further is a scroll or a drag. */
export const HOLD_DRIFT_PX = 10
/** How long after a hold the browser's own long-press menu is kept shut. */
const MENU_MS = 800

let pending: (() => void) | null = null

/** Ends the hold a press could still become: a drag has started, however slowly, and is no wish to read. */
export const forgetHold = (): void => pending?.()

/** The events of a hold; spread them on the element. */
export interface HoldHandlers {
  onPointerDown(event: PointerEvent<HTMLElement>): void
  onPointerMove(event: PointerEvent<HTMLElement>): void
  onPointerUp(): void
  onPointerCancel(): void
  onContextMenu(event: MouseEvent<HTMLElement>): void
}

/**
 * Calls `onHold` once a press (the main button of a mouse) has rested on the element for `HOLD_MS`, and swallows the
 * click that ends it however late it comes, so a card held to be read is neither played nor chosen. `onMenu` is a right click.
 */
export function useCardHold(
  onHold: (element: HTMLElement) => void,
  onMenu?: (element: HTMLElement) => void,
): HoldHandlers {
  const latest = useRef({ onHold, onMenu })
  useEffect(() => {
    latest.current = { onHold, onMenu }
  })
  const timer = useRef<number | undefined>(undefined)
  useEffect(() => () => window.clearTimeout(timer.current), [])
  const start = useRef({ x: 0, y: 0 })
  const touching = useRef(false)
  const heldAt = useRef(Number.NEGATIVE_INFINITY)
  return useMemo(() => {
    const cancel = (): void => {
      window.clearTimeout(timer.current)
      touching.current = false
      if (pending === cancel) pending = null
    }
    return {
      onPointerDown(event) {
        cancel()
        heldAt.current = Number.NEGATIVE_INFINITY
        const mouse = event.pointerType === 'mouse'
        if (event.button > 0 || (mouse && (event.ctrlKey || event.metaKey))) return
        touching.current = event.pointerType === 'touch'
        const element = event.currentTarget
        start.current = { x: event.clientX, y: event.clientY }
        pending = cancel
        timer.current = window.setTimeout(() => {
          pending = null
          heldAt.current = Date.now()
          swallowEnd(mouse)
          latest.current.onHold(element)
        }, HOLD_MS)
      },
      onPointerMove(event) {
        if (Math.hypot(event.clientX - start.current.x, event.clientY - start.current.y) > HOLD_DRIFT_PX)
          cancel()
      },
      onPointerUp: cancel,
      onPointerCancel: cancel,
      onContextMenu(event) {
        // The browser's own long-press menu (a picture to save) stays closed under a finger.
        if (touching.current || Date.now() - heldAt.current < MENU_MS) event.preventDefault()
        else if (latest.current.onMenu !== undefined && !fromKey(event)) {
          event.preventDefault()
          cancel()
          latest.current.onMenu(event.currentTarget)
        }
      },
    }
  }, [])
}

/** Whether a menu was asked for by the Menu key or Shift+F10, which report no place. */
export const fromKey = (event: Pick<MouseEvent, 'clientX' | 'clientY'>): boolean =>
  event.clientX === 0 && event.clientY === 0
