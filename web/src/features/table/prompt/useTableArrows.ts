/**
 * The arrow keys from nowhere: while nothing has the keyboard, an arrow lands on the card a player most likely wants,
 * so the hand and the board are one key away and not a walk through every pod (`docs/ui-design.md`, Keys).
 */
import { useEffect } from 'react'
import { useGame } from '@/features/game/gameContext'
import type { PlayState } from '@/play/store'
import { partsNow } from '../laterCode'
import { boardChoice, litObjects } from './homeKeys'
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
  // The floating panel of an opening hand holds the hand's one copy.
  const opening = [...document.querySelectorAll<HTMLElement>('button[data-opening-card]')]
  return [...opening, ...first, ...cardsOf('hand'), ...cardsOf('own'), ...cardsOf('opponents')]
}

/** How many frames the marks of a new question may take before the focus is judged by them. */
const MARKED_AFTER = 3
/** How many frames a question may take to be drawn. */
const MOST_FRAMES = 120

/**
 * Lets go of the focus on a card that a new question does not take: the card that asked it, or the target just pressed.
 * Space then presses the main answer and an arrow lands on what the new question lights. At priority the focus stays,
 * so a player who reads the hand keeps the place.
 */
export function useLetGo(): void {
  const { session } = useGame()
  useEffect(() => {
    let frame = 0
    // The frames are counted from the one that shows the question `id`, however long a slow page takes to draw it.
    const look = (id: number, left: number, tries: number): void => {
      const drawn = document.querySelector(`[data-decision-id="${id}"]`) !== null
      if (tries > 0 && (left > 0 || !drawn)) {
        frame = requestAnimationFrame(() => look(id, drawn ? left - 1 : MARKED_AFTER, tries - 1))
        return
      }
      const at = document.activeElement
      if (
        at instanceof HTMLElement &&
        at.matches('[data-area] button[data-object-id]') &&
        !litObjects().includes(at)
      )
        at.blur()
    }
    // Watched beside React: the table does not draw for a question.
    const ask = ({ pending }: PlayState): void => {
      cancelAnimationFrame(frame)
      if (pending !== null && !('Priority' in pending.decision.kind))
        look(pending.id, MARKED_AFTER, MOST_FRAMES)
    }
    ask(session.store.getState())
    const stop = session.store.subscribe((state, before) => {
      if (state.pending?.id !== before.pending?.id) ask(state)
    })
    return () => {
      stop()
      cancelAnimationFrame(frame)
    }
  }, [session])
}

/**
 * Lands on a card of the table at a plain arrow key that nothing else has the keyboard for, and during a board choice goes
 * from one lit card to the next one that way (`litArrows.ts`).
 */
export function useTableArrows(): void {
  useEffect(() => {
    // Before the row the card stands in, whose arrows stop at every card.
    const onLit = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
      if (!(event.target instanceof HTMLElement) || !boardChoice()) return
      const to = partsNow()?.litStep(litObjects(), event.target, event.key) ?? null
      if (to === null) return
      event.preventDefault()
      event.stopPropagation()
      to.focus()
    }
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
    document.addEventListener('keydown', onLit, true)
    document.addEventListener('keydown', onKeyDown)
    return () => {
      document.removeEventListener('keydown', onLit, true)
      document.removeEventListener('keydown', onKeyDown)
    }
  }, [])
}
