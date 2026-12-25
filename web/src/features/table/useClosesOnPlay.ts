import { useEffect, useRef } from 'react'
import type { MouseEvent } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { useMarksStore } from './prompt/marks'

/** What a list of cards in a dialog spreads on its content (`useClosesOnPlay`). */
export interface ClosesOnPlay {
  onClickCapture: (event: MouseEvent) => void
  finalFocus: () => boolean
}

/**
 * Closes a list of cards (a graveyard, exile, the top of a library) once a card pressed in it was played: `close` is
 * called when the decision the press answered is gone, so what the play asks next (targets, the payment) is not
 * covered. A press that only opens the card's choices, or that nothing takes, leaves the list open, and so does a
 * decision that changes while the viewer only looks.
 */
export function useClosesOnPlay(open: boolean, close: () => void): ClosesOnPlay {
  const marks = useMarksStore()
  // A shut list follows no decision: each table has a dozen, and every question would draw them all.
  const asked = usePlay((state) => (open ? (state.pending?.id ?? null) : null))
  // The decision that stood when a card of the list was pressed for it.
  const pressedFor = useRef<typeof asked>(null)
  const played = useRef(false)
  const latest = useRef(close)
  useEffect(() => {
    latest.current = close
  })
  useEffect(() => {
    if (!open) pressedFor.current = null
    else if (pressedFor.current === null) played.current = false
    else if (pressedFor.current !== asked) {
      pressedFor.current = null
      played.current = true
      latest.current()
    }
  }, [open, asked])
  return {
    // The question that follows a play keeps the focus it took; a list closed by hand gives it back to its chip.
    finalFocus: () => !played.current,
    onClickCapture: (event) => {
      if (!(event.target instanceof Element)) return
      const card = event.target.closest<HTMLElement>('button[data-object-id]')?.dataset.objectId
      const mark = card === undefined ? undefined : marks.markOf(Number(card))
      if (mark === 'legal' || mark === 'selected') pressedFor.current = asked
    },
  }
}
