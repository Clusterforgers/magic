import type { ObjectView, PlayerId } from '@/protocol/generated'

/** The most options of a player's own cards that stand first: those with a number key. */
const MOST = 10

/**
 * The places of the `labels` of a long list (creature types, card types) that the cards of `seat` have, the one most of
 * them have first. `asker` is left out: the card that asks for a type is seldom played for its own.
 */
export function ownFirst(
  labels: readonly string[],
  objects: Iterable<ObjectView>,
  seat: PlayerId | null,
  asker: number,
): number[] {
  const cards = new Map<string, number>()
  for (const object of objects) {
    if (object.owner !== seat || object.id === asker) continue
    for (const type of [...object.types, ...object.subtypes]) cards.set(type, (cards.get(type) ?? 0) + 1)
  }
  return labels
    .map((label, place) => ({ place, cards: cards.get(label) ?? 0 }))
    .filter(({ cards }) => cards > 0)
    .sort((a, b) => b.cards - a.cards || a.place - b.place)
    .slice(0, MOST)
    .map(({ place }) => place)
}
