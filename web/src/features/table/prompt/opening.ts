/**
 * The card marks of this seat's decision, set in the store update that brings or ends it, so the table draws them in
 * the decision's own commit and not in a second one its prompt's layout effect sets off.
 */
import type { PendingDecision, PlayState, PlayStore } from '@/play/store'
import { NO_MARKS, NO_NOTES } from './marks'
import type { MarksStore, Opening } from './marks'
import { ownDecision } from './ownDecision'
import { priorityOpening } from './priorityMarks'

/** What an answered decision leaves: no marks and no notes. */
const NONE: Opening = { marks: NO_MARKS, notes: NO_NOTES, toggles: false }

/**
 * The marks and notes `pending` opens with, worked out from its options and the table as its prompt does; null for a
 * kind whose prompt publishes them as it mounts.
 */
export function openingOf(pending: PendingDecision, state: PlayState): Opening | null {
  const { kind } = pending.decision
  return 'Priority' in kind ? priorityOpening(kind.Priority, state) : null
}

/**
 * Keeps `marks` with this seat's decision in `store`: a new decision opens with its kind's marks (`openingOf`) and an
 * answered one leaves none, in the same store update. A kind with no opening leaves the marks to its prompt
 * (`useCardMarks`). Returns the unsubscribe.
 */
export function followDecisions(marks: MarksStore, store: PlayStore): () => void {
  let shown = ownDecision(store.getState())?.id ?? null
  return store.subscribe((state) => {
    const pending = ownDecision(state)
    const id = pending?.id ?? null
    if (id === shown) return
    shown = id
    const opening = pending === null ? NONE : openingOf(pending, state)
    if (opening !== null) marks.open(opening)
  })
}
