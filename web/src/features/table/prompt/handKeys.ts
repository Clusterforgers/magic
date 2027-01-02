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

const NO_NOTES: CardNotes = new Map()

/** `said` with the key of each card: the cards hold one set of notes, so both are written together. */
export function keyedNotes(keys: ReadonlyMap<string, ObjectId>, said: CardNotes): CardNotes {
  const notes = new Map(said)
  for (const [key, id] of keys) notes.set(id, { words: '', ...said.get(id), key })
  return notes
}

/**
 * Writes the key on each card of the viewer's hand in `offered`, with what the prompt has `said` of its cards, and calls
 * `choose` with the card whose key is pressed.
 */
export function useHandKeys(
  offered: ReadonlySet<ObjectId>,
  choose: (id: ObjectId) => void,
  said: CardNotes = NO_NOTES,
): void {
  const { game } = useGame()
  const cards = usePlay((state) => playerOf(state, state.view?.viewer ?? -1)?.hand.cards ?? NO_CARDS)
  const objects = usePlay((state) => state.objectsById)
  const { ids } = useHandOrder(game, cards, objects)
  const keys = useMemo(() => handKeys(ids, offered), [ids, offered])
  useCardNotes(useMemo(() => keyedNotes(keys, said), [keys, said]))
  usePromptKeys(Object.fromEntries([...keys].map(([key, id]) => [key, () => choose(id)])))
}
