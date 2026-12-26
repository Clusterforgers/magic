import { useCallback, useState } from 'react'
import type { FocusEvent, KeyboardEvent } from 'react'
import type { ObjectId } from '@/protocol/generated'

/** The object id a focused element belongs to, or null; `mark` is the attribute that holds it. */
export function objectIdOf(element: Element, mark = 'data-object-id'): ObjectId | null {
  const raw = element.closest(`[${mark}]`)?.getAttribute(mark)
  // `Number('')` is 0, which would be taken for the id of the first object.
  if (raw === null || raw === undefined || raw.trim() === '') return null
  const id = Number(raw)
  return Number.isInteger(id) ? id : null
}

/** Where an arrow key moves among `count` items from `index`, or null for a key that does not move. */
export function rovingTarget(key: string, index: number, count: number): number | null {
  if (count === 0) return null
  switch (key) {
    case 'ArrowRight':
    case 'ArrowDown':
      return Math.min(index + 1, count - 1)
    case 'ArrowLeft':
    case 'ArrowUp':
      return Math.max(index - 1, 0)
    case 'Home':
      return 0
    case 'End':
      return count - 1
    default:
      return null
  }
}

/** The arrow that points the other way across a row. */
const MIRRORED: Readonly<Record<string, string>> = { ArrowLeft: 'ArrowRight', ArrowRight: 'ArrowLeft' }

/** What a list of cards spreads on its element and which card is its one tab stop. */
export interface Roving {
  /** The card that is in the tab order: the last one focused, else the first. */
  current: ObjectId | null
  onFocus(event: FocusEvent<HTMLElement>): void
  onKeyDown(event: KeyboardEvent<HTMLElement>): void
}

/**
 * Roving focus for a row of cards: Tab enters the row once, the arrow keys, Home and End move within it. A row of 40
 * permanents is then one stop, not forty. Cards are found by `data-object-id`, so the row needs no refs. A row laid
 * out `fromRight` (its first card at the right) swaps the left and right arrows, so each moves the way it points. `mark`
 * is the attribute with the id on the row's buttons.
 */
export function useRoving(ids: readonly ObjectId[], fromRight = false, mark = 'data-object-id'): Roving {
  const [last, setLast] = useState<ObjectId | null>(null)
  const current = last !== null && ids.includes(last) ? last : (ids[0] ?? null)
  const onFocus = useCallback(
    (event: FocusEvent<HTMLElement>) => {
      const id = objectIdOf(event.target, mark)
      if (id !== null) setLast(id)
    },
    [mark],
  )
  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLElement>) => {
      if (event.altKey || event.ctrlKey || event.metaKey) return
      const cards = [...event.currentTarget.querySelectorAll<HTMLElement>(`button[${mark}]`)]
      const index = cards.findIndex((card) => card === document.activeElement)
      const key = fromRight ? (MIRRORED[event.key] ?? event.key) : event.key
      const to = rovingTarget(key, Math.max(index, 0), cards.length)
      if (index < 0 || to === null) return
      event.preventDefault()
      cards[to]?.focus()
    },
    [fromRight, mark],
  )
  return { current, onFocus, onKeyDown }
}
