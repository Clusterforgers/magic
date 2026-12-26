/** Which cards the table draws, so a prompt asks for the others in its own pictures and lets the table take these. */
import { useEffect, useLayoutEffect, useState } from 'react'
import type { ObjectId } from '@/protocol/generated'
import { liesBelow } from '../useLitBelow'

/** A board that scrolls when its cards do not fit. */
const ZONE = '[data-slot="battlefield-zone"]'

const NONE: ReadonlySet<ObjectId> = new Set()

/** The card `id` as a board or the hand draws it (a card of the table carries `data-size`; a chip does not). */
const cardOnTable = (id: ObjectId, root: ParentNode): HTMLElement | null =>
  root.querySelector(
    `:is([data-area="opponents"], [data-area="own"], [data-area="hand"]) button[data-object-id="${id}"][data-size]`,
  )

/** Whether a board or the hand draws the card `id`. */
export const drawnOnTable = (id: ObjectId, root: ParentNode = document): boolean =>
  cardOnTable(id, root) !== null

/** Whether the table draws every card of `ids` where a player sees it without scrolling a board, wherever that board is scrolled to now. */
export function allInSight(ids: readonly ObjectId[], root: ParentNode = document): boolean {
  return ids.every((id) => {
    const card = cardOnTable(id, root)
    const zone = card?.closest<HTMLElement>(ZONE) ?? null
    return card !== null && (zone === null || !liesBelow(card, zone, 0))
  })
}

const same = (a: ReadonlySet<ObjectId>, b: ReadonlySet<ObjectId>): boolean =>
  a.size === b.size && [...a].every((id) => b.has(id))

/**
 * The cards of `ids` the table draws, read after every render (the boards lay out a frame after a prompt arrives, and
 * a focused board changes which seats are drawn). The same set until it changes.
 */
export function useDrawnCards(ids: readonly ObjectId[]): ReadonlySet<ObjectId> {
  const [drawn, setDrawn] = useState(NONE)
  // oxlint-disable-next-line react-hooks/exhaustive-deps -- read after every render; the same set is kept
  useLayoutEffect(() => {
    const now = new Set(ids.filter((id) => drawnOnTable(id)))
    setDrawn((was) => (same(was, now) ? was : now))
  })
  return drawn
}

/**
 * Whether the table shows every card of `ids` at once (`allInSight`), read after every render and whenever a board or
 * one of its lanes takes another size. True until the first reading, so a window nobody needs never flashes up.
 */
export function useAllInSight(ids: readonly ObjectId[]): boolean {
  const [shown, setShown] = useState(true)
  // oxlint-disable-next-line react-hooks/exhaustive-deps -- read after every render; the same answer is kept
  useEffect(() => {
    const read = (): void => setShown(allInSight(ids))
    let frame = requestAnimationFrame(read)
    if (typeof ResizeObserver !== 'function') return () => cancelAnimationFrame(frame)
    const sizes = new ResizeObserver(() => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(read)
    })
    for (const box of document.querySelectorAll(`${ZONE}, ${ZONE} [data-lane]`)) sizes.observe(box)
    return () => {
      cancelAnimationFrame(frame)
      sizes.disconnect()
    }
  })
  return shown
}
