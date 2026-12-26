import { useEffect, useRef } from 'react'

/** Anything that takes Space or Enter for itself: controls, links, fields, menus and the like. */
const TAKES_KEYS = [
  'button',
  'a[href]',
  'input',
  'textarea',
  'select',
  'summary',
  '[contenteditable]:not([contenteditable="false"])',
  '[role="button"]',
  '[role="link"]',
  '[role="menuitem"]',
  '[role="menu"]',
  '[role="checkbox"]',
  '[role="switch"]',
  '[role="tab"]',
  '[role="option"]',
  '[role="dialog"]',
  '[role="alertdialog"]',
].join(',')

/**
 * Whether a key pressed with `target` focused is the table's to use: nothing is focused, or what is focused takes no
 * keys of its own. A card, a button, the chat box or an open dialog keeps its Space and Enter.
 */
export function isFocusFree(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return true
  if (target === document.body || target === document.documentElement) return true
  return target.closest(TAKES_KEYS) === null
}

/**
 * The card a press of the pointer left the focus on, null for any other target. Its player is not on the keyboard's way
 * through the table: Space answers, as it does with nothing focused, and does not press the card again.
 */
export function pointedCard(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof HTMLElement)) return null
  const card = target.closest<HTMLElement>('button[data-object-id]:not([data-candidate])')
  return card === null || card.matches(':focus-visible') ? null : card
}

/** The two keys of the primary controls. */
export type PrimaryKey = 'space' | 'enter'

/** What each primary key does. */
export type PrimaryKeys = Record<PrimaryKey, () => void>

/** Which primary key a press is, or null: a plain Space or Enter, once (a key held down repeats), no modifier. */
export function primaryKeyOf(event: KeyboardEvent): PrimaryKey | null {
  if (event.repeat || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return null
  if (event.key === ' ') return 'space'
  if (event.key === 'Enter') return 'enter'
  return null
}

/**
 * The keys of the primary controls while `enabled`: a plain Space or Enter that no control or field has focus for, or
 * a Space after a press of the pointer on a card (`pointedCard`), calls its function in `keys`. The default action (scrolling for Space) is suppressed only when it does.
 */
export function usePrimaryKey(keys: PrimaryKeys, enabled: boolean): void {
  const latest = useRef(keys)
  useEffect(() => {
    latest.current = keys
  })
  useEffect(() => {
    if (!enabled) return
    const onKeyDown = (event: KeyboardEvent): void => {
      const key = primaryKeyOf(event)
      if (key === null || event.defaultPrevented) return
      const card = key === 'space' ? pointedCard(event.target) : null
      if (card === null && !isFocusFree(event.target)) return
      // A button left with the focus would press itself when the key goes up.
      card?.blur()
      event.preventDefault()
      latest.current[key]()
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [enabled])
}
