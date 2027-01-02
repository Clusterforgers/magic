import { useRef } from 'react'
import { usePlay } from '@/features/game/gameContext'
import type { PlayState } from '@/play/store'
import { sameJson } from '@/play/view'

/**
 * Like zustand's `useShallow`, but compares deeply: a selector may return a small object holding arrays, and the
 * component redraws only when its content changes. Keep the selected value small and plain JSON.
 */
export function useStable<S, U>(selector: (state: S) => U): (state: S) => U {
  const previous = useRef<{ value: U } | null>(null)
  return (state) => {
    const next = selector(state)
    if (previous.current !== null && sameJson(previous.current.value, next)) return previous.current.value
    previous.current = { value: next }
    return next
  }
}

/** The cards of the table by their id. */
type Objects = PlayState['objectsById']

/**
 * What `pick` makes of the table's cards, worked out again only when one changes and the same value while it comes out
 * equal: a mark drawn from two cards is not drawn anew for each of a hundred others. Keep what it picks small and plain.
 */
export function useOfObjects<U>(pick: (objects: Objects) => U, deps: readonly unknown[]): U {
  const last = useRef<{ objects: Objects; deps: readonly unknown[]; value: U } | null>(null)
  return usePlay((state) => {
    const objects = state.objectsById
    const before = last.current
    const same = before !== null && deps.every((dep, at) => Object.is(dep, before.deps[at]))
    if (same && before.objects === objects) return before.value
    const next = pick(objects)
    const value = before !== null && sameJson(before.value, next) ? before.value : next
    last.current = { objects, deps, value }
    return value
  })
}
