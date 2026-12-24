/** Keeps a box at a card of the table (`boxPlace`): the questions of an announcement and the menu of what a card can do. */
import { useLayoutEffect } from 'react'
import type { RefObject } from 'react'
import { boxPlace } from './cardBox'

/** How long a pressed hand card takes to settle, in ms: the box is placed again then. */
const SETTLE_MS = 260

/**
 * Places `box` at the card `find` gives, off the card and the pass buttons and inside the window; again when the box
 * changes size, when the window does and once a lifted hand card has settled. On a phone's width it does nothing: the
 * box is a sheet at the foot there.
 */
export function useBoxAt(box: RefObject<HTMLElement | null>, find: () => Element | null, key: unknown): void {
  useLayoutEffect(() => {
    const element = box.current
    if (element === null) return undefined
    const place = (): void => {
      const at = find()?.getBoundingClientRect()
      if (at === undefined || at.width === 0 || window.innerWidth < 640) return
      const clear = document.querySelector('[data-region="controls"]')?.getBoundingClientRect()
      const { left, top } = boxPlace(
        at,
        { width: element.offsetWidth, height: element.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        clear === undefined ? [] : [clear],
      )
      element.style.setProperty('--mx', `${left}px`)
      element.style.setProperty('--my', `${top}px`)
    }
    place()
    const settled = setTimeout(place, SETTLE_MS)
    const watcher = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(place)
    watcher?.observe(element)
    window.addEventListener('resize', place)
    return () => {
      clearTimeout(settled)
      watcher?.disconnect()
      window.removeEventListener('resize', place)
    }
    // `find` is made anew by each render; the card it finds is `key`'s.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [box, key])
}
