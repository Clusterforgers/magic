import type { ObjectId } from '@/protocol/generated'

/**
 * Whether each card can stand for a kind of its own ("an artifact, a creature and a land"), its kinds the bits of a
 * number.
 */
export function standTogether(cards: readonly number[]): boolean {
  const held = new Map<number, number>()
  const place = (card: number, tried: Set<number>): boolean => {
    for (let kind = 0; kind < 32; kind += 1) {
      if (((cards[card] ?? 0) & (1 << kind)) === 0 || tried.has(kind)) continue
      tried.add(kind)
      const other = held.get(kind)
      if (other === undefined || place(other, tried)) {
        held.set(kind, card)
        return true
      }
    }
    return false
  }
  return cards.every((_, card) => place(card, new Set()))
}

/** The kinds of `ids`, by the place of each in `from`. */
export function kindsOf(
  from: readonly ObjectId[],
  kinds: readonly number[],
  ids: readonly ObjectId[],
): number[] {
  return ids.map((id) => kinds[from.indexOf(id)] ?? 0)
}

/** The cards of `from` that no kind is left for beside the ones `chosen`; none without a rule about kinds. */
export function withoutKind(
  from: readonly ObjectId[],
  kinds: readonly number[] | undefined,
  chosen: readonly ObjectId[],
): Set<ObjectId> {
  if (kinds === undefined || kinds.length === 0) return new Set()
  return new Set(
    from.filter((id) => !chosen.includes(id) && !standTogether(kindsOf(from, kinds, [...chosen, id]))),
  )
}
