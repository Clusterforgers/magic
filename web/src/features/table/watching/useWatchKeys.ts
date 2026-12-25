import { useEffect } from 'react'
import type { PlayerId } from '@/protocol/generated'

/** How many seats have a key. */
export const MOST_KEYS = 9

/** What takes a digit for itself: a field, or a window over the table. */
const TAKES_DIGITS =
  'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="dialog"], [role="menu"]'

/** The side a key asks for: a seat for 1 to 9 in the order of `seats`, null (the table's) for 0, undefined for any other. */
export function sideOfKey(key: string, seats: readonly PlayerId[]): PlayerId | null | undefined {
  if (!/^\d$/.test(key)) return undefined
  return key === '0' ? null : seats[Number(key) - 1]
}

/** Moves a spectator by the keys 1 to 9 (the seats in order) and 0 (the table's side); nothing without seats. */
export function useWatchKeys(seats: readonly PlayerId[], go: (seat: PlayerId | null) => void): void {
  useEffect(() => {
    if (seats.length === 0) return
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || event.repeat || event.altKey || event.ctrlKey || event.metaKey) return
      if (event.target instanceof Element && event.target.closest(TAKES_DIGITS) !== null) return
      const side = sideOfKey(event.key, seats)
      if (side === undefined) return
      event.preventDefault()
      go(side)
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [seats, go])
}
