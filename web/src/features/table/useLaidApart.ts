import { useMemo, useState } from 'react'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { ownDecision } from './prompt/ownDecision'

const NONE: ReadonlySet<ObjectId> = new Set()

const covers = (all: ReadonlySet<ObjectId>, some: ReadonlySet<ObjectId>): boolean =>
  [...some].every((id) => all.has(id))

/**
 * The cards of a board that stand outside their piles: the `marked` ones, and until the turn ends those the last
 * priority marked. Priority comes and goes with every pass; piles that closed after each and opened for the next would
 * resize and move the whole board twice for it. What a single question marks goes back to its piles once it is answered.
 */
export function useLaidApart(marked: ReadonlySet<ObjectId>): ReadonlySet<ObjectId> {
  const turn = usePlay((state) => state.view?.turn.number ?? null)
  const priority = usePlay((state) => {
    const kind = ownDecision(state)?.decision.kind
    return typeof kind === 'object' && 'Priority' in kind
  })
  const [held, setHeld] = useState({ turn, marked: NONE })
  const now = priority && marked.size > 0 ? marked : held.turn === turn ? held.marked : NONE
  if (held.turn !== turn || held.marked !== now) setHeld({ turn, marked: now })
  return useMemo(
    () => (covers(now, marked) ? now : covers(marked, now) ? marked : new Set([...now, ...marked])),
    [now, marked],
  )
}
