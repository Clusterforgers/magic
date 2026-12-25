import { useEffect } from 'react'
import type { FocusEvent, MouseEvent, PointerEvent } from 'react'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { useFingerHold } from './fingerHold'
import type { HoldHandlers } from './fingerHold'
import { learnedHold } from './holdTip'
import { onceMoved, pressedByFinger } from './pointerRest'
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
 * Hover (mouse only, once it moves: `pointerRest.ts`) and keyboard focus show the card's preview, leaving hides it, a click pins it. A click the caller
 * handles (`onClick`: the card plays, taps or is chosen) pins nothing: it is an act and not a request to look, and a
 * pinned preview covers a part of the table (the prompt among it) until it is closed. `dockFrom` names the element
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
  const hold = useFingerHold((card) => {
    learnedHold()
    const now = preview.get()
    // A pin on the card already pinned would close it.
    if (now?.pinned !== true || now.id !== id) preview.pin(id, anchor(card), shown)
  })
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
      // A finger that chose a card leaves the focus on it: its preview would lie over the next question.
      if (!pressedByFinger()) preview.show(id, anchor(event.currentTarget))
    },
    onBlur: () => preview.hide(id),
  }
}
