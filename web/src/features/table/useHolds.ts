/** The tiles of a card as the store has them, and the room they take under a hovered picture. */
import { useMemo } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { heldIds, holdLine, holdsOf, holdsTitle, MOST_LINES, MOST_PICTURES } from './holds'
import type { Hold } from './holds'
import { useSeatNamer, useViewerSeat } from './names'

/** The height a row of tiles takes under the preview's picture (its gap included), in px. */
export const HOLDS_ROW_PX = 104
/** What the name over the tiles adds. */
const TITLE_PX = 20

/** The tiles of `object`, read from the store; the same list until one of its cards changes. */
export function useHolds(object: ObjectView): readonly Hold[] {
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const seen = usePlay(useShallow((state) => heldIds(object).map((id) => state.objectsById[id])))
  return useMemo(() => {
    const cards = new Map<ObjectId, ObjectView>(seen.flatMap((card) => (card ? [[card.id, card]] : [])))
    return holdsOf(object, { name, viewer, card: (id) => cards.get(id) })
  }, [object, seen, name, viewer])
}

/** What the tiles take under a hovered picture: the height of their row, or the lines they are when they are many. */
export function holdsRoom(holds: readonly Hold[]): { px: number; lines: readonly string[] } {
  if (holds.length === 0) return { px: 0, lines: [] }
  const title = holdsTitle(holds) === null ? 0 : TITLE_PX
  if (holds.length > MOST_PICTURES) return { px: title, lines: holds.slice(0, MOST_LINES + 1).map(holdLine) }
  return { px: HOLDS_ROW_PX + title, lines: [] }
}
