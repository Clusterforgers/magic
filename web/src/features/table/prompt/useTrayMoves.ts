/** The moves of cards in trays (`Trays.tsx`): Alt with the arrow keys, and the focus that stays with a moved card. */
import { useEffect, useRef } from 'react'
import type { KeyboardEvent, RefObject } from 'react'
import type { ObjectId } from '@/protocol/generated'

/** The arrow keys that move the focused card toward the top (-1) or the bottom (1) of its tray. */
const ARROWS: Readonly<Record<string, -1 | 1>> = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }

/**
 * The element that holds the cards, and `keep`, which names the button just used by a selector: once `cards` changed, that
 * button has the focus again, since a moved card is a new place in the page, which can drop it.
 */
export function useKeptFocus<Root extends HTMLElement>(
  cards: unknown,
): { root: RefObject<Root | null>; keep: (button: string) => void } {
  const root = useRef<Root>(null)
  const pressed = useRef<string | null>(null)
  useEffect(() => {
    const last = pressed.current
    pressed.current = null
    if (last !== null) root.current?.querySelector<HTMLButtonElement>(last)?.focus()
  }, [cards])
  return {
    root,
    keep: (button) => {
      pressed.current = button
    },
  }
}

/** The key handler of trays: Alt with an arrow key moves the focused card by one place through `move`. */
export const arrowMoves =
  (move: (id: ObjectId, by: -1 | 1) => void) =>
  (event: KeyboardEvent<HTMLElement>): void => {
    if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const by = ARROWS[event.key]
    if (by === undefined || !(event.target instanceof Element)) return
    const id = event.target.closest('[data-card]')?.getAttribute('data-card')
    if (id === null || id === undefined) return
    event.preventDefault()
    move(Number(id), by)
  }

/** The button of the card `id` that does `move`, as a selector. */
export const moveButton = (id: ObjectId, move: string): string =>
  `button[data-card="${id}"][data-move="${move}"]`
