import { useCallback, useEffect } from 'react'
import type { FocusEvent, KeyboardEvent, MouseEvent, PointerEvent } from 'react'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { useCardHold } from '@/lib/cardHold'
import type { HoldHandlers } from '@/lib/cardHold'
import { learnedHold } from './holdTip'
import { onceMoved, pressedByPointer } from './pointerRest'
import { anchorOf, usePreviewStore } from './preview'
import { hotkeyOf } from './prompt/usePromptKeys'
import { READ_KEY } from './readKey'

/** The battlefield of any seat. */
const BOARD = '[data-battlefield-seat]'

/** How soon after a card was played, tapped or chosen a click on it is the second half of a double press. */
const DOUBLE_MS = 500
/** How far apart in px the two halves of a double press may land. */
const DOUBLE_PX = 24
/** The card a click acted with last, when and where. */
let acted: { id: ObjectId; at: number; x: number; y: number } | null = null

/** Whether a click on `id` is the second half of the press that acted last: on its card, or on the one that lies there now. */
function secondHalf(id: ObjectId, event: MouseEvent<HTMLElement>): boolean {
  if (acted === null || event.timeStamp - acted.at >= DOUBLE_MS) return false
  return acted.id === id || Math.hypot(event.clientX - acted.x, event.clientY - acted.y) <= DOUBLE_PX
}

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
 * an act and not a request to look, so on a battlefield it ends the look a hover or the focus began, and the second click of
 * a pair asks for no look either. `dockFrom` names the element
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
        const card = event.currentTarget
        // What comes next is on the other boards, which the large picture of a permanent would lie over.
        if (card.closest(BOARD) !== null) preview.hide(id)
        acted = { id, at: event.timeStamp, x: event.clientX, y: event.clientY }
        onClick(card)
        return
      }
      // A double press plays the card and finds it asking, or finds its neighbour in its place: the picture of either would
      // lie over the question.
      if (secondHalf(id, event)) return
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
      if (!pressedByPointer()) preview.show(id, anchor(event.currentTarget), shown)
    },
    onBlur: () => preview.hide(id),
  }
}

/**
 * R read from a control that stands for a card without showing it on focus, such as a row to order: the handler of a
 * `keydown` on the row of the card `id`. A card already on show has the key first (`useReading.ts`).
 */
export function useReadKey(): (id: ObjectId | undefined) => (event: KeyboardEvent<HTMLElement>) => void {
  const preview = usePreviewStore()
  return useCallback(
    (id) => (event) => {
      if (id === undefined || event.shiftKey || hotkeyOf(event.nativeEvent) !== READ_KEY) return
      event.preventDefault()
      learnedHold()
      preview.pin(id, anchorOf(event.currentTarget))
    },
    [preview],
  )
}
