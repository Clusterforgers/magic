import { useSyncExternalStore } from 'react'

const COARSE = '(pointer: coarse)'

/** A phone whose window is lower than 640 px, where the player's pod is lower too (`SHORT_PHONE`, `boardSplit.ts`). */
const SHORT = '(max-width: 639px) and (max-height: 639px) and (pointer: coarse)'

// jsdom has no matchMedia; an environment without one has a fine pointer.
const query = (media: string): MediaQueryList | null =>
  typeof window.matchMedia === 'function' ? window.matchMedia(media) : null

const follow =
  (media: string) =>
  (onChange: () => void): (() => void) => {
    const list = query(media)
    list?.addEventListener('change', onChange)
    return () => list?.removeEventListener('change', onChange)
  }
const followCoarse = follow(COARSE)
const followShort = follow(SHORT)

/** True while the main pointer is a finger (a touch screen), read now. */
export function hasCoarsePointer(): boolean {
  return query(COARSE)?.matches ?? false
}

const isShortPhone = (): boolean => query(SHORT)?.matches ?? false

/** True in a phone's window lower than 640 px; follows a turn of the phone. */
export function useShortPhone(): boolean {
  return useSyncExternalStore(followShort, isShortPhone, () => false)
}

/** True while the main pointer is a finger; follows a change of device. */
export function useCoarsePointer(): boolean {
  return useSyncExternalStore(followCoarse, hasCoarsePointer, () => false)
}
