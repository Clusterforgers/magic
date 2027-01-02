import { useRef } from 'react'
import { usePlay } from '@/features/game/gameContext'
import type { PlayerId, PlayerView } from '@/protocol/generated'
import { playerOf } from './selectors'

/** True when `a` and `b` differ in nothing but the clock of the seat's turns; the fold keeps every part that is equal (`play/view.ts`). */
function sameButClock(a: PlayerView, b: PlayerView): boolean {
  const keys = Object.keys(b) as (keyof PlayerView)[]
  return (
    keys.length === Object.keys(a).length &&
    keys.every((key) => key === 'turn_time_ms' || Object.is(a[key], b[key]))
  )
}

/**
 * The player at `seat`. Their turn's clock runs on with every message, so a pod that reads the whole player would be
 * drawn anew for each pass: a change of the clock alone is none here, and `TurnTimeMark` reads the clock itself.
 */
export function usePlayer(seat: PlayerId): PlayerView | undefined {
  const last = useRef<PlayerView | undefined>(undefined)
  return usePlay((state) => {
    const next = playerOf(state, seat)
    if (next !== undefined && last.current !== undefined && sameButClock(last.current, next))
      return last.current
    last.current = next
    return next
  })
}
