/** The corner of your board that the controls dock's body lies over, or may, where it grows upwards past its cell. */
import { useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'
import type { FitBox, FitNotch } from './fit'

/** The room kept between your cards and the dock's edge, in px. */
export const NOTCH_GAP_PX = 4

/**
 * The resting height of the dock's body in px (`ControlsDock`): its head line, a sentence and the pass controls, and
 * the answers of the common decisions (a block, a choice of targets, a payment, an order). The body is never lower, so
 * the corner it covers is clear at all times and those decisions move no card; a taller one adds its own height.
 */
export const DOCK_DECISION_PX = 180

/** The dock's cell, which keeps the hand row's height. */
const DOCK_CELL = '[data-region="controls"]'

/** The dock's body, which grows upwards over the board on a short window (`ControlsDock`). */
const DOCK_BODY = '[data-region="controls"] [data-slot="dock-body"]'

/** A box's edges in window px. */
export interface Edges {
  left: number
  top: number
  right: number
  bottom: number
}

/** The part of `zone`'s content box under `body`, from the content's right and bottom edges; null where they do not meet. */
export function notchOf(
  zone: Edges,
  padding: { right: number; bottom: number },
  body: Edges,
): FitNotch | null {
  const right = zone.right - padding.right
  const bottom = zone.bottom - padding.bottom
  const width = Math.ceil(right - body.left + NOTCH_GAP_PX)
  const height = Math.ceil(bottom - body.top + NOTCH_GAP_PX)
  if (width <= NOTCH_GAP_PX || height <= NOTCH_GAP_PX || body.right <= zone.left) return null
  return { width, height }
}

const same = (a: FitNotch | null, b: FitNotch | null): boolean =>
  a === b || (a !== null && b !== null && a.width === b.width && a.height === b.height)

/** The dock's corner over a board: what its body covers now, and what it covers at the common decisions too. */
export interface DockNotch {
  covered: FitNotch | null
  kept: FitNotch | null
}

const NO_NOTCH: DockNotch = { covered: null, kept: null }

/**
 * The corner of `zone` the dock's body covers, and the one it covers at the common decisions (`DOCK_DECISION_PX`),
 * followed as either changes size; none while they do not meet, or when `on` is false (an opponent's board, a
 * phone, whose dock is a bar under the hand).
 */
export function useDockNotch(
  zone: RefObject<HTMLElement | null>,
  on: boolean,
  box: FitBox | null,
): DockNotch {
  const [notch, setNotch] = useState<DockNotch>(NO_NOTCH)
  useLayoutEffect(() => {
    const element = zone.current
    const body = on ? document.querySelector(DOCK_BODY) : null
    const cell = on ? document.querySelector(DOCK_CELL) : null
    if (element === null || body === null || cell === null) {
      setNotch(NO_NOTCH)
      return
    }
    const measure = (): void => {
      const style = getComputedStyle(element)
      const px = (value: string): number => parseFloat(value) || 0
      const grown = body.getBoundingClientRect()
      const top = Math.min(grown.top, cell.getBoundingClientRect().bottom - DOCK_DECISION_PX)
      const zoneBox = element.getBoundingClientRect()
      const padding = { right: px(style.paddingRight), bottom: px(style.paddingBottom) }
      const covered = notchOf(zoneBox, padding, grown)
      const kept = notchOf(zoneBox, padding, {
        left: grown.left,
        top,
        right: grown.right,
        bottom: grown.bottom,
      })
      setNotch((was) => (same(was.covered, covered) && same(was.kept, kept) ? was : { covered, kept }))
    }
    measure()
    if (typeof ResizeObserver !== 'function') return
    const observer = new ResizeObserver(measure)
    observer.observe(body)
    observer.observe(cell)
    observer.observe(element)
    return () => observer.disconnect()
  }, [zone, on, box])
  return notch
}

/** `box` with the dock's corner as its notch. */
export function withNotch(box: FitBox | null, notch: FitNotch | null): FitBox | null {
  return box === null || notch === null ? box : { ...box, notch }
}
