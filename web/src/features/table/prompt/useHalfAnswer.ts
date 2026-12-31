import { useEffect } from 'react'
import { holdPage } from '@/lib/newPage'

/** Where a press may be part of an answer: the dock, the question, a card, a player and whatever window a decision opens. */
const PLACES =
  '[data-region="controls"], [data-decision], [data-object-id], [data-seat], [data-seat-tile], [role="dialog"]'

/**
 * Keeps the page while an answer is half given: from the first press on the dock, a card or a player, or the first key,
 * until the decision is gone. A pass has no half (`whole`): the page may go at any time.
 */
export function useHalfAnswer(whole: boolean): void {
  useEffect(() => {
    if (whole) return undefined
    let begun = false
    const press = (event: Event): void => {
      if (event.target instanceof Element && event.target.closest(PLACES) !== null) begun = true
    }
    const key = (event: KeyboardEvent): void => {
      const field = event.target instanceof Element && event.target.closest('input, textarea') !== null
      if (!field && !['Tab', 'Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) begun = true
    }
    document.addEventListener('pointerdown', press, true)
    document.addEventListener('keydown', key, true)
    const release = holdPage(() => begun)
    return () => {
      document.removeEventListener('pointerdown', press, true)
      document.removeEventListener('keydown', key, true)
      release()
    }
  }, [whole])
}
