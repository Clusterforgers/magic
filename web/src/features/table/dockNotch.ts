/** The corner of your board that the controls dock's body lies over, or may, where it grows upwards past its cell. */
import { useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'
import type { FitBox, FitNotch } from './fit'

/** The room kept between your cards and the dock's edge, in px. */
export const NOTCH_GAP_PX = 4

/**
 * The height in px the dock's body takes at the common decisions (a choice of targets, a payment, an attack): the corner
 * it grows over is kept clear at all times, so those decisions move no card; a taller one adds its own height.
 */
export const DOCK_DECISION_PX = 196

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

/** How far a window standing on `floor` must rise so that the dock's body, whose top edge is `top`, covers none of it. */
export function dockLift(floor: number, top: number): number {
  return top >= floor ? 0 : Math.ceil(floor - top + NOTCH_GAP_PX)
}

/** Where a window stands by the dock: the room kept free under it and at its right, in px. */
export interface DockStand {
  bottom: number
  right: number
}

/** A window over the dock with less height than this stands beside it, if this width is there. */
export const STAND_LEAST = { height: 220, width: 340 }

/**
 * How a window at the foot of `host` keeps clear of the dock's `body`: over it, or beside it at the full height where
 * too little is left over it (a phone on its side).
 */
export function dockStand(host: Edges, body: Edges): DockStand {
  const bottom = dockLift(host.bottom, body.top)
  if (bottom === 0) return NO_STAND
  const low = host.bottom - host.top - bottom < STAND_LEAST.height
  const beside = body.left - NOTCH_GAP_PX - host.left
  if (!low || beside < STAND_LEAST.width) return { bottom, right: 0 }
  return { bottom: 0, right: Math.ceil(host.right - body.left + NOTCH_GAP_PX) }
}

const NO_STAND: DockStand = { bottom: 0, right: 0 }

/** `dockStand` of the window `ref` in its parent, followed as the dock grows; no room kept while `on` is false. */
export function useDockStand(ref: RefObject<HTMLElement | null>, on: boolean): DockStand {
  const [stand, setStand] = useState(NO_STAND)
  useLayoutEffect(() => {
    const host = ref.current?.parentElement ?? null
    const body = document.querySelector(DOCK_BODY)
    if (!on || host === null || body === null) {
      setStand(NO_STAND)
      return undefined
    }
    const measure = (): void => {
      const box = host.getBoundingClientRect()
      const style = getComputedStyle(host)
      const px = (value: string): number => parseFloat(value) || 0
      const next = dockStand(
        {
          left: box.left + px(style.paddingLeft),
          top: box.top + px(style.paddingTop),
          right: box.right - px(style.paddingRight),
          bottom: box.bottom - px(style.paddingBottom),
        },
        body.getBoundingClientRect(),
      )
      setStand((was) => (was.bottom === next.bottom && was.right === next.right ? was : next))
    }
    measure()
    if (typeof ResizeObserver !== 'function') return undefined
    const observer = new ResizeObserver(measure)
    observer.observe(body)
    observer.observe(host)
    return () => observer.disconnect()
  }, [ref, on])
  return stand
}

/** `box` with the dock's corner as its notch. */
export function withNotch(box: FitBox | null, notch: FitNotch | null): FitBox | null {
  return box === null || notch === null ? box : { ...box, notch }
}
