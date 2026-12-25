/**
 * The arrow keys from nowhere: while nothing has the keyboard, an arrow lands on the card a player most likely wants,
 * so the hand and the board are one key away and not a walk through every pod (`docs/ui-design.md`, Keys).
 */
import { useEffect } from 'react'
import { litObjects } from './homeKeys'
import { isFocusFree } from './usePrimaryKey'

const ARROWS: ReadonlySet<string> = new Set(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'])

const cardsOf = (area: string): HTMLElement[] => [
  ...document.querySelectorAll<HTMLElement>(`[data-area="${area}"] button[data-object-id]`),
]

/** What an arrow tries, best first: at priority the hand's lit cards, else what the question lights; then any card. */
export function landings(): HTMLElement[] {
  const lit = litObjects()
  const priority = document.querySelector('[data-decision="Priority"]') !== null
  const inHand = (card: HTMLElement): boolean => card.closest('[data-area="hand"]') !== null
  const first = priority ? [...lit.filter(inHand), ...lit.filter((card) => !inHand(card))] : lit
  return [...first, ...cardsOf('hand'), ...cardsOf('own'), ...cardsOf('opponents')]
}

/** Lands on a card of the table at a plain arrow key that nothing else has the keyboard for. */
export function useTableArrows(): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
      if (!ARROWS.has(event.key) || !isFocusFree(event.target)) return
      for (const card of landings()) {
        card.focus()
        // A card in a hidden part of the table does not take the focus.
        if (document.activeElement !== card) continue
        event.preventDefault()
        return
      }
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [])
}
