/** The number keys of a choice among the hand: 1 to 9 and 0 stand on the first ten cards on offer, in the order drawn. */
import { useMemo } from 'react'
import { useGame, usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { playerOf } from '../selectors'
import { useHandOrder } from '../useHandOrder'
import { NUMBER_KEYS } from './choiceText'
import { useCardNotes } from './marks'
import type { CardNotes } from './marks'
import { usePromptKeys } from './usePromptKeys'

const NO_CARDS: readonly ObjectId[] = []

/** The key of each card of `offered`, for the first ten in the order `drawn`. */
export function handKeys(drawn: readonly ObjectId[], offered: ReadonlySet<ObjectId>): Map<string, ObjectId> {
  const cards = drawn.filter((id) => offered.has(id))
  return new Map(NUMBER_KEYS.slice(0, cards.length).map((key, at) => [key, cards[at] as ObjectId]))
}

/** Writes the key on each card of the viewer's hand in `offered` and calls `choose` with the card whose key is pressed. */
export function useHandKeys(offered: ReadonlySet<ObjectId>, choose: (id: ObjectId) => void): void {
  const { game } = useGame()
  const cards = usePlay((state) => playerOf(state, state.view?.viewer ?? -1)?.hand.cards ?? NO_CARDS)
  const objects = usePlay((state) => state.objectsById)
  const { ids } = useHandOrder(game, cards, objects)
  const keys = useMemo(() => handKeys(ids, offered), [ids, offered])
  const notes = useMemo<CardNotes>(
    () => new Map([...keys].map(([key, id]) => [id, { key, words: '' }])),
    [keys],
  )
  useCardNotes(notes)
  usePromptKeys(Object.fromEntries([...keys].map(([key, id]) => [key, () => choose(id)])))
}
