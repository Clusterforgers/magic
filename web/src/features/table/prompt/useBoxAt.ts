/** Keeps a box at a card of the table (`boxPlace`): the questions of an announcement and the menu of what a card can do. */
import { useLayoutEffect } from 'react'
import type { RefObject } from 'react'
import { boxPlace, restingRect } from './cardBox'

const NONE = (): readonly Element[] => []

/** How long the table may take to settle around a pressed card, in ms: the box is placed again then. */
const SETTLE_MS = 260

/**
 * Places `box` at the card `find` gives, off the card and the pass buttons and inside the window, where the card
 * ends up (`restingRect`), so the box stands still while the card rises or lies down; again when the box changes size
 * or the window does. On a phone's width it does nothing: the
 * box is a sheet at the foot there. `targets` are cards that answer as well, which it keeps off.
 */
export function useBoxAt(
  box: RefObject<HTMLElement | null>,
  find: () => Element | null,
  key: unknown,
  targets: () => readonly Element[] = NONE,
): void {
  useLayoutEffect(() => {
    const element = box.current
    if (element === null) return undefined
    const place = (): void => {
      const card = find()
      if (card === null || window.innerWidth < 640) return
      const at = restingRect(card)
      if (at.right <= at.left) return
      const clear = document.querySelector('[data-region="controls"]')?.getBoundingClientRect()
      const { left, top } = boxPlace(
        at,
        { width: element.offsetWidth, height: element.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        clear === undefined ? [] : [clear],
        targets().map((one) => one.getBoundingClientRect()),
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
    // `find` and `targets` are made anew by each render; the card they look from is `key`'s.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [box, key])
}
