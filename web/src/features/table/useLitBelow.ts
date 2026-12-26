import { useCallback, useEffect, useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'

/** The room left over a card that is brought into view. */
const GAP_PX = 6

/** Where `element` starts down the page by the layout alone: a card still gliding to its place counts at that place. */
function topOf(element: HTMLElement): number {
  let top = 0
  for (let at: Element | null = element; at instanceof HTMLElement; at = at.offsetParent) top += at.offsetTop
  return top
}

/** Whether more than half of `card` lies below the lower edge of the board `zone`, scrolled down by `scrolled`. */
export function liesBelow(card: HTMLElement, zone: HTMLElement, scrolled = zone.scrollTop): boolean {
  return topOf(card) + card.offsetHeight / 2 > topOf(zone) + zone.clientHeight + scrolled
}

/** The cards a question lights, and those that came since the viewer's last turn. */
const LIT = 'button[data-object-id][data-highlight="legal"]'
export const CAME = 'button[data-object-id][data-news="New"]'

/** The cards of `zone`, those a question lights by default, that lie mostly below its lower edge, top to bottom. */
export function litBelow(zone: HTMLElement, which = LIT): HTMLElement[] {
  return [...zone.querySelectorAll<HTMLElement>(which)].filter((card) => liesBelow(card, zone))
}

/**
 * How many cards that can be chosen now lie below the edge of a board that scrolls, and what brings the next of them
 * into view; with `CAME` for `which`, the same of the cards that came since the viewer's last turn. Read while `asking`,
 * after every new `fit`, mark and scroll of the board.
 */
export function useLitBelow(
  ref: RefObject<HTMLElement | null>,
  asking: boolean,
  fit: unknown,
  which = LIT,
): { count: number; show: () => void } {
  const [count, setCount] = useState(0)
  const read = useCallback(() => {
    const zone = ref.current
    setCount(!asking || zone === null ? 0 : litBelow(zone, which).length)
  }, [ref, asking, which])
  // The marks of a question are written by its prompt after the board has drawn: a frame later they stand.
  useLayoutEffect(() => {
    if (!asking) {
      setCount(0)
      return undefined
    }
    const zone = ref.current
    if (zone === null) return undefined
    let frame = requestAnimationFrame(read)
    const again = (): void => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(read)
    }
    const marks = typeof MutationObserver === 'function' ? new MutationObserver(again) : null
    marks?.observe(zone, { subtree: true, childList: true, attributeFilter: ['data-highlight', 'data-news'] })
    // A lane that wraps its cards into another line grows without a new fit.
    const sizes = typeof ResizeObserver === 'function' ? new ResizeObserver(again) : null
    sizes?.observe(zone)
    for (const lane of zone.querySelectorAll('[data-lane]')) sizes?.observe(lane)
    return () => {
      cancelAnimationFrame(frame)
      sizes?.disconnect()
      marks?.disconnect()
    }
  }, [ref, asking, fit, read])
  useEffect(() => {
    const zone = ref.current
    if (!asking || zone === null) return undefined
    zone.addEventListener('scroll', read, { passive: true })
    return () => zone.removeEventListener('scroll', read)
  }, [ref, asking, read])
  const show = useCallback(() => {
    const zone = ref.current
    const next = zone === null ? undefined : litBelow(zone, which)[0]
    if (zone === null || next === undefined) return
    zone.scrollTo({ top: topOf(next) - topOf(zone) - GAP_PX })
  }, [ref, which])
  return { count, show }
}
