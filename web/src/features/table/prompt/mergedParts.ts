/** The cards of a merged permanent a question lists one by one, each by its own print (pure). */
import type { ObjectId, ObjectView } from '@/protocol/generated'

/**
 * The view of each of `cards`: the one the table knows, or, when a listed permanent is merged, that of the card in it. The
 * card whose id the permanent keeps is one of them, so it stands by its own name and picture and not by the pile's.
 */
export function withMergedParts(
  cards: readonly ObjectId[],
  known: readonly (ObjectView | undefined)[],
): (ObjectView | undefined)[] {
  const parts = new Map<ObjectId, ObjectView>()
  for (const whole of known) {
    const merged = whole?.merged ?? []
    // A question about the permanent alone names the permanent.
    if (whole === undefined || merged.filter((card) => cards.includes(card.id)).length < 2) continue
    for (const { id, name, identity } of merged) {
      parts.set(id, {
        id,
        name,
        identity,
        owner: whole.owner,
        controller: whole.controller,
        zone: whole.zone,
        mana_cost: null,
        supertypes: [],
        types: [],
        subtypes: [],
        colors: [],
        power: null,
        toughness: null,
        abilities: [],
        permanent: null,
      })
    }
  }
  return cards.map((id, at) => parts.get(id) ?? known[at])
}
