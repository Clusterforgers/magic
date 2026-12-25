import { useMemo } from 'react'
import type { KeyboardEvent, MouseEvent } from 'react'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { clausesOf, opensClauses, showClauses } from './clauses'
import { useMenuStore } from './menuStore'
import type { MenuStore } from './menuStore'
import { pressedByFinger } from '../pointerRest'
import { anchorOf, usePreviewStore } from '../preview'
import { fromKey } from '@/lib/cardHold'
import { useArmed, usePickStore } from './panel/pick'

/** The events that open the menu of one card; spread them on its element. Empty where there is no menu to open. */
export interface ManualMenuHandlers {
  onContextMenu?(event: MouseEvent<HTMLElement>): void
  onKeyDown?(event: KeyboardEvent<HTMLElement>): void
  onClickCapture?(event: MouseEvent<HTMLElement>): void
}

const NONE: ManualMenuHandlers = {}

/** Whether a key press asks for the menu: `m`, the Menu key or Shift+F10, with no other modifier. */
export function opensMenu(
  event: Pick<KeyboardEvent, 'key' | 'shiftKey' | 'ctrlKey' | 'altKey' | 'metaKey'>,
): boolean {
  if (event.ctrlKey || event.altKey || event.metaKey) return false
  if (event.key === 'ContextMenu') return true
  if (event.key === 'F10') return event.shiftKey
  return event.key.toLowerCase() === 'm' && !event.shiftKey
}

function openAt(store: MenuStore, id: ObjectId, element: HTMLElement, x: number, y: number): void {
  store.open({ id, x, y, opener: element })
}

/** Opens the menu below the element, for a key press. */
function openBelow(store: MenuStore, id: ObjectId, element: HTMLElement): void {
  const { left, bottom } = element.getBoundingClientRect()
  openAt(store, id, element, left, bottom)
}

/**
 * What opens the manual menu of a card: a right click, which also keeps the card large beside it, and the keyboard
 * (`m`, the Menu key, Shift+F10) while the card is focused; a card held opens its preview, which has a Commands button. A
 * seat that only watches has none, and its right click reads the card. A card with
 * clauses left to the table also lists them on `h`, for a seat that plays and one that watches.
 */
export function useManualMenu(id: ObjectId): ManualMenuHandlers {
  const store = useMenuStore()
  const picks = usePickStore()
  const preview = usePreviewStore()
  const armed = useArmed()
  const plays = usePlay((state) => state.seat !== null && state.view?.spectator !== true)
  const clauses = usePlay((state) => {
    const object = state.objectsById[id]
    return object !== undefined && clausesOf(object).length > 0
  })
  return useMemo(() => {
    if (store === null) return NONE
    // The list of the clauses is for everybody who sees the card; the focused card is its opener.
    const lists = (event: KeyboardEvent<HTMLElement>): boolean => {
      if (!clauses || event.target !== event.currentTarget || !opensClauses(event)) return false
      event.preventDefault()
      showClauses(store, id, event.currentTarget, event.currentTarget)
      return true
    }
    if (!plays) return clauses ? { onKeyDown: lists } : NONE
    // The panel waits for a card: any press on this one, by mouse, key or finger, chooses it and does nothing else.
    if (armed && picks !== null) {
      const choose = (event: MouseEvent<HTMLElement>): void => {
        event.preventDefault()
        event.stopPropagation()
        picks.dispatch({ type: 'choose', card: id })
      }
      return { onContextMenu: choose, onClickCapture: choose }
    }
    return {
      onContextMenu(event) {
        event.preventDefault()
        // A finger held on a card reads it (`lib/cardHold.ts`); the preview it opens leads on to this menu.
        if (pressedByFinger()) return
        // The Menu key and Shift+F10 report no position; the card's corner stands for it.
        if (fromKey(event)) return openBelow(store, id, event.currentTarget)
        // The card stays large beside its commands (`useReading.ts`), so a right click reads it too.
        preview.pin(id, anchorOf(event.currentTarget), undefined, undefined, true)
        openAt(store, id, event.currentTarget, event.clientX, event.clientY)
      },
      onKeyDown(event) {
        if (lists(event) || event.target !== event.currentTarget || !opensMenu(event)) return
        event.preventDefault()
        openBelow(store, id, event.currentTarget)
      },
    }
  }, [store, picks, preview, armed, plays, clauses, id])
}
