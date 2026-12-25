import { createContext, useContext } from 'react'
import type { ObjectId } from '@/protocol/generated'

/** What parts of the table drawn for a replay may ask of it. */
export interface ReplayWalk {
  /** The next step in which a card does something; null when none does, `loading` while later steps are on their way. */
  nextOf(card: ObjectId): number | 'loading' | null
  go(step: number): void
  /** Says which card the viewer looks at, for the key; null when they look at none. */
  look(card: ObjectId | null): void
}

export const ReplayWalkContext = createContext<ReplayWalk | null>(null)

export const useReplayWalk = (): ReplayWalk | null => useContext(ReplayWalkContext)
