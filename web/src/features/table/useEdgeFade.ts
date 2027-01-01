import { useLayoutEffect } from 'react'
import type { RefObject } from 'react'

/** Which edges of a scrolling zone hide more: none, the bottom (at the top of the zone), the top, or both. */
export type Fade = 'none' | 'top' | 'bottom' | 'both'

/** The fade for a zone with these scroll metrics in px; one px of slack covers fractional scroll positions. */
export function fadeOf(scrollTop: number, clientHeight: number, scrollHeight: number): Fade {
  const room = scrollHeight - clientHeight
  if (room <= 1) return 'none'
  if (scrollTop <= 1) return 'bottom'
  return scrollTop >= room - 1 ? 'top' : 'both'
}

/** What moves in the zone now and comes to rest: a card that slides to its place lengthens the zone until it is there. */
function moving(zone: HTMLElement): Animation[] {
  if (typeof zone.getAnimations !== 'function') return []
  return zone
    .getAnimations({ subtree: true })
    .filter((one) => one.playState === 'running' && Number.isFinite(one.effect?.getComputedTiming().endTime))
}

/**
 * Keeps `data-fade` of a scrolling zone (the `fade-scroll` utility of `index.css`) equal to what is hidden above and
 * below, so a zone that cannot show everything fades the edge that hides more instead of ending in a hard cut. It is
 * read once what moves has come to rest, for no box changes its size when a card that slid past the edge arrives.
 */
export function useEdgeFade(ref: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const zone = ref.current
    if (zone === null) return
    let waits = false
    let gone = false
    const update = (): void => {
      const next = fadeOf(zone.scrollTop, zone.clientHeight, zone.scrollHeight)
      if (waits) return
      const now = next === 'none' ? [] : moving(zone)
      if (now.length === 0) {
        if (zone.dataset['fade'] !== next) zone.dataset['fade'] = next
        return
      }
      waits = true
      void Promise.allSettled(now.map((one) => one.finished)).then(() => {
        waits = false
        if (!gone) update()
      })
    }
    update()
    zone.addEventListener('scroll', update, { passive: true })
    // What the zone holds changes the scroll height without changing the zone's own box.
    const sizes = typeof ResizeObserver === 'function' ? new ResizeObserver(update) : null
    const watchChildren = (): void => {
      sizes?.disconnect()
      sizes?.observe(zone)
      for (const child of zone.children) sizes?.observe(child)
      update()
    }
    watchChildren()
    const children = typeof MutationObserver === 'function' ? new MutationObserver(watchChildren) : null
    children?.observe(zone, { childList: true })
    return () => {
      gone = true
      zone.removeEventListener('scroll', update)
      sizes?.disconnect()
      children?.disconnect()
    }
  }, [ref])
}
