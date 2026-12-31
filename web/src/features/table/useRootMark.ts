import { useLayoutEffect } from 'react'

const holders = new Map<string, number>()

/**
 * Sets `mark` on the page's root element while `on`, before the browser paints. For a style that asks "is this open
 * anywhere": a `:has()` that looks down a whole table makes the browser style every element of it again at each change
 * of the page, a mark on the root restyles only what the rule names.
 */
export function useRootMark(mark: `data-${string}`, on: boolean): void {
  useLayoutEffect(() => {
    if (!on) return
    const add = (by: number): void => {
      const count = (holders.get(mark) ?? 0) + by
      holders.set(mark, count)
      document.documentElement.toggleAttribute(mark, count > 0)
    }
    add(1)
    return () => add(-1)
  }, [mark, on])
}

/** On the root while a choice window stands over the boards; gone while it is folded away (View table, Pick on board). */
export const CHOICE_OVER = 'data-choice-over'

/** On the root while the decision sheet of a phone stands open over your board. */
export const SHEET_OVER = 'data-sheet-over'

/** On the root while a strip of tiles of full height stands under the top bar. */
export const TILES_UNDER_BAR = 'data-tiles-under-bar'
