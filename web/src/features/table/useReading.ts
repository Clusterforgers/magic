/** What the presses and keys of a table do while its card preview is up: hovered, a key pins it; pinned, it is read. */
import { useCallback, useEffect, useLayoutEffect, useRef } from 'react'
import type { RefObject } from 'react'
import { swallowPress } from '@/lib/swallow'
import { learnedHold } from './holdTip'
import { useMenuStore } from './manual/menuStore'
import { pressedByKey } from './pointerRest'
import { READ_KEY } from './readKey'
import type { PreviewStore, PreviewTarget } from './preview'
import { hotkeyOf } from './prompt/usePromptKeys'
import { isFocusFree } from './prompt/usePrimaryKey'

/** What lies over the panel and belongs to it: the commands of its card, the reminder of a keyword, the coach of a lesson. */
const OVER = '[data-slot="manual-menu"], [data-slot="popover-content"], [data-coach-layer]'

/** Keys that move on through the panel or are no key of the table. */
const FREE = new Set(['Tab', 'Shift', 'Control', 'Alt', 'Meta'])
/** How far an arrow and a page key scroll the panel, in px and as a share of its height. */
const LINE_PX = 60
const PAGE = 0.85

/** The parts of the panel that can scroll, the panel itself first. */
function scrollerOf(panel: HTMLElement): HTMLElement {
  const details = panel.querySelector<HTMLElement>('[data-slot="preview-details"]')
  return details !== null && details.scrollHeight > details.clientHeight + 1 ? details : panel
}

/** How far `key` scrolls a box `height` px high, or null when it scrolls nothing. */
function scrollOf(event: KeyboardEvent, height: number): number | null {
  if (event.key === 'ArrowDown') return LINE_PX
  if (event.key === 'ArrowUp') return -LINE_PX
  if (event.key === 'PageDown' || (event.key === ' ' && !event.shiftKey)) return height * PAGE
  if (event.key === 'PageUp' || event.key === ' ') return -height * PAGE
  if (event.key === 'End') return Number.MAX_SAFE_INTEGER
  if (event.key === 'Home') return Number.MIN_SAFE_INTEGER
  return null
}

/** Whether what is typed at `target` is text. */
const inField = (target: EventTarget | null): boolean =>
  target instanceof Element && target.closest('input, textarea, select, [contenteditable]') !== null

/** Whether an ancestor of `element` can still scroll by `dy`: the wheel is that list's. */
function scrollsAround(element: Element | null, dy: number): boolean {
  for (let at = element; at instanceof HTMLElement && at !== document.body; at = at.parentElement) {
    if (at.scrollHeight <= at.clientHeight + 1 && at.scrollWidth <= at.clientWidth + 1) continue
    const { overflowY, overflowX } = getComputedStyle(at)
    const down = at.scrollHeight - at.clientHeight
    if (/auto|scroll/.test(overflowY) && down > 1 && (dy > 0 ? at.scrollTop < down - 1 : at.scrollTop > 0))
      return true
    // A line of cards moves sideways under the wheel (`useWheelSideways`).
    if (/auto|scroll/.test(overflowX) && at.scrollWidth > at.clientWidth + 1) return true
  }
  return false
}

/**
 * Hovered or focused, R pins the preview and the wheel over the card scrolls the panel's text. Pinned, the card is
 * being read and the table waits as it was: a press outside the panel closes it and does nothing else, Escape and R
 * close it, the arrows, Space and the page keys scroll it, M opens the card's commands (`commands`), and no other key
 * reaches the table. The panel takes the focus; a player on the keyboard gets it back at the card. Returns what closes it.
 */
export function useReading(
  target: PreviewTarget,
  panel: RefObject<HTMLElement | null>,
  store: PreviewStore,
  commands?: () => void,
): () => void {
  const { id, pinned, menu } = target
  const menus = useMenuStore()
  const latest = useRef({ target, commands })
  useEffect(() => {
    latest.current = { target, commands }
  })

  useEffect(() => {
    if (pinned) return undefined
    const onKey = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || hotkeyOf(event) !== READ_KEY || event.shiftKey) return
      if (inField(event.target)) return
      event.preventDefault()
      event.stopImmediatePropagation()
      learnedHold()
      const { anchor, shown, custom } = latest.current.target
      store.pin(id, anchor, shown, custom)
    }
    const onWheel = (event: WheelEvent): void => {
      const box = panel.current
      if (box === null || event.ctrlKey || event.deltaY === 0 || !(event.target instanceof Element)) return
      if (box.scrollHeight <= box.clientHeight + 1 || scrollsAround(event.target, event.deltaY)) return
      event.preventDefault()
      box.scrollTop += event.deltaMode === 1 ? event.deltaY * 20 : event.deltaY
    }
    window.addEventListener('keydown', onKey, true)
    window.addEventListener('wheel', onWheel, { passive: false })
    return () => {
      window.removeEventListener('keydown', onKey, true)
      window.removeEventListener('wheel', onWheel)
    }
  }, [id, pinned, panel, store])

  // Where a player on the keyboard goes on from. A mouse gets no card back: Space would play it.
  const from = useRef<HTMLElement | null>(null)
  useLayoutEffect(() => {
    if (!pinned) return
    const at = document.activeElement
    // Already in the panel: the place to go back to is known.
    if (panel.current?.contains(at) === true) return
    from.current = pressedByKey() && at instanceof HTMLElement && at !== document.body ? at : null
    // The menu beside it takes the focus for itself.
    if (menu !== true) panel.current?.focus({ preventScroll: true })
  }, [id, pinned, menu, panel])
  // The panel is a later part of the page (`laterParts.ts`): commands that closed before it came take the card with them.
  useLayoutEffect(() => {
    if (menu === true && menus !== null && menus.get() === null) store.dismiss()
  }, [menu, menus, store])
  const close = useCallback((): void => {
    // While the pin still holds: focus on a card shows its preview otherwise.
    if (from.current?.isConnected === true) from.current.focus({ preventScroll: true })
    menus?.close()
    store.dismiss()
  }, [store, menus])

  useEffect(() => {
    if (!pinned) return undefined
    const mine = (hit: Element): boolean =>
      panel.current?.contains(hit) === true || hit.closest(OVER) !== null
    const away = (event: PointerEvent): void => {
      if (!(event.target instanceof Element) || mine(event.target)) return
      swallowPress(event)
      menus?.close()
      store.dismiss()
    }
    const onKey = (event: KeyboardEvent): void => {
      const box = panel.current
      if (box === null || FREE.has(event.key) || event.ctrlKey || event.metaKey || event.altKey) return
      const at = event.target instanceof Element ? event.target : null
      // A menu, a reminder or a field over the panel, the chat among them, keeps its keys.
      if ((at !== null && at.closest(OVER) !== null) || inField(at)) return
      const key = hotkeyOf(event)
      // A button of the panel keeps Enter, Space and the arrows; a letter would answer the question under the card.
      const letter = key !== null && key !== ' '
      if (box.contains(at) && !isFocusFree(at) && event.key !== 'Escape' && !letter) return
      event.stopImmediatePropagation()
      event.preventDefault()
      if (event.key === 'Escape' || event.key === 'Enter' || key === READ_KEY) close()
      else if (key === 'm') latest.current.commands?.()
      else {
        const scroller = scrollerOf(box)
        const by = scrollOf(event, scroller.clientHeight)
        if (by !== null) scroller.scrollTop += by
      }
    }
    // The commands a right click opened go, and the card they are for goes with them, unless it is being read.
    let kept = false
    const press = (event: Event): void => {
      kept = event.target instanceof Node && panel.current?.contains(event.target) === true
    }
    const closes =
      menu === true ? menus?.subscribe(() => menus.get() === null && !kept && store.dismiss()) : undefined
    window.addEventListener('pointerdown', press, true)
    window.addEventListener('pointerdown', away, true)
    window.addEventListener('keydown', onKey, true)
    return () => {
      closes?.()
      window.removeEventListener('pointerdown', press, true)
      window.removeEventListener('pointerdown', away, true)
      window.removeEventListener('keydown', onKey, true)
    }
  }, [id, pinned, menu, menus, panel, store, close])
  return close
}
