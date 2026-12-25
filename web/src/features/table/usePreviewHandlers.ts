import { useEffect } from 'react'
import type { FocusEvent, MouseEvent, PointerEvent } from 'react'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { useCardHold } from '@/lib/cardHold'
import type { HoldHandlers } from '@/lib/cardHold'
import { learnedHold } from './holdTip'
import { onceMoved, pressedByPointer } from './pointerRest'
import { anchorOf, usePreviewStore } from './preview'

/** The events that drive the preview of one card; spread them on its element. */
export interface PreviewHandlers extends HoldHandlers {
  onClick(event: MouseEvent<HTMLElement>): void
  onPointerEnter(event: PointerEvent<HTMLElement>): void
  onPointerLeave(): void
  onFocus(event: FocusEvent<HTMLElement>): void
  onBlur(): void
}

/**
 * Hover (mouse only, once it moves: `pointerRest.ts`) and keyboard focus show the card's preview, leaving hides it. A card held
 * (finger, pen or mouse, `lib/cardHold.ts`) and a right click pin it wherever the card stands, and so does the R key
 * (`useReading.ts`). A click pins it too unless the caller handles it (`onClick`: the card plays, taps or is chosen): that is
 * an act and not a request to look. `dockFrom` names the element
 * the preview docks away from when it is not the card itself (the grid a prompt's cards sit in, so the panel keeps its
 * side as the pointer crosses the cards). `shown` is a card the view may not hold (a revealed one): the preview draws it.
 */
export function usePreviewHandlers(
  id: ObjectId,
  onClick?: (card: HTMLElement) => void,
  dockFrom?: (card: HTMLElement) => Element,
  shown?: ObjectView,
): PreviewHandlers {
  const preview = usePreviewStore()
  // An element that leaves the screen while hovered gets no pointer-leave.
  useEffect(() => () => preview.hide(id), [preview, id])
  const anchor = (card: HTMLElement) => anchorOf(dockFrom === undefined ? card : dockFrom(card))
  const read = (card: HTMLElement): void => {
    learnedHold()
    const now = preview.get()
    // A pin on the card already pinned would close it.
    if (now?.pinned !== true || now.id !== id) preview.pin(id, anchor(card), shown)
  }
  const hold = useCardHold(read, read)
  return {
    ...hold,
    onClick(event) {
      if (onClick !== undefined) {
        onClick(event.currentTarget)
        return
      }
      preview.pin(id, anchor(event.currentTarget), shown)
    },
    onPointerEnter(event) {
      if (event.pointerType !== 'mouse') return
      const card = event.currentTarget
      onceMoved(card, event.nativeEvent, () => preview.show(id, anchor(card), shown))
    },
    onPointerLeave: () => preview.hide(id),
    onFocus(event) {
      // A press that chose a card leaves the focus on it, and a menu it closed gives it back: the preview would lie over
      // the next question.
      if (!pressedByPointer()) preview.show(id, anchor(event.currentTarget))
    },
    onBlur: () => preview.hide(id),
  }
}
