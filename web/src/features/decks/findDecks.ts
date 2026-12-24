/** Finding a deck in a long list: the words of the search and the order. Pure, so tables test it. */
import type { DeckListItem } from '@/protocol/generated'
import { formatLabel } from './format'

/** The fewest decks that get a search: fewer are seen at a glance. */
export const FIND_FROM_DECKS = 6

/** How the list is ordered: the last saved first, or by name. */
export type DeckOrder = 'saved' | 'name'

/** The orders offered, with their labels. */
export const DECK_ORDERS: ReadonlyArray<{ key: DeckOrder; label: string }> = [
  { key: 'saved', label: 'Last saved' },
  { key: 'name', label: 'By name' },
]

// Case and accents make no difference: "lim-dul" finds "Lim-Dûl".
const fold = (text: string): string => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

/** The decks that hold every word of `query` in their name, commanders or format, in `order`; `saved` keeps the server's. */
export function findDecks(decks: readonly DeckListItem[], query: string, order: DeckOrder): DeckListItem[] {
  const words = fold(query).split(/\s+/).filter(Boolean)
  const found = decks.filter((deck) => {
    const text = fold(
      [deck.name, formatLabel(deck.format), ...deck.commanders.map((card) => card.name)].join(' '),
    )
    return words.every((word) => text.includes(word))
  })
  return order === 'name' ? found.sort((a, b) => a.name.localeCompare(b.name)) : found
}
