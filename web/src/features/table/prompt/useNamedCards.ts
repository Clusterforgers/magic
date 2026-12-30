/** The cards a question is about, with the names that tell them apart. */
import { useMemo } from 'react'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { askerWords } from './choiceText'
import { uniqueNames } from './combatText'
import { withMergedParts } from './mergedParts'
import { useObjects } from './useCombatNames'

/** What a question about `cards` of `source` says: who asks, each card's view, and its name, numbered among equal ones. */
export function useNamedCards(
  source: ObjectId,
  cards: readonly ObjectId[],
): {
  asker: string
  objectOf: (id: ObjectId) => ObjectView | undefined
  nameOf: (id: ObjectId) => string
} {
  const [asking, ...seen] = useObjects(useMemo(() => [source, ...cards], [source, cards]))
  const known = withMergedParts(cards, seen)
  const objectOf = (id: ObjectId) => known[cards.indexOf(id)]
  const names = uniqueNames(cards.map((id) => ({ id, name: objectOf(id)?.name ?? 'A card' })))
  return { asker: askerWords(asking?.name), objectOf, nameOf: (id) => names.get(id) ?? 'A card' }
}
