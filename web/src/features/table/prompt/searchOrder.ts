/** The order a search of a library lists its cards in: the likely ones first, where the number keys and the eye reach them. */
import type { ManaCost, ObjectId, ObjectView } from '@/protocol/generated'
import { manaValue } from './payment'

/** The colour each basic land type makes. */
const LAND_COLORS: ReadonlyMap<string, string> = new Map([
  ['Plains', 'White'],
  ['Island', 'Blue'],
  ['Swamp', 'Black'],
  ['Mountain', 'Red'],
  ['Forest', 'Green'],
])

/** What the searching player has, as the search reads it. */
export interface SearchTable {
  /** Their lands on the battlefield. */
  lands: readonly ObjectView[]
  /** The cards in their hand. */
  hand: readonly ObjectView[]
}

const isLand = (object: ObjectView): boolean => object.types.includes('Land')

const colorsOf = (object: ObjectView): string[] =>
  isLand(object) ? object.subtypes.flatMap((type) => LAND_COLORS.get(type) ?? []) : []

const costOf = (cost: ManaCost | null): number => (cost === null ? 0 : manaValue(cost))

/**
 * How far down the list a card stands: a land making a colour your lands lack and your hand asks for, then one your
 * lands lack, then the cards you could cast soonest, then the other lands; a card the view does not hold stands last.
 */
function rankOf(
  object: ObjectView | undefined,
  has: ReadonlySet<string>,
  asked: ReadonlySet<string>,
  lands: number,
): number {
  if (object === undefined) return Number.MAX_SAFE_INTEGER
  if (isLand(object)) {
    const fresh = colorsOf(object).filter((color) => !has.has(color))
    if (fresh.length === 0) return 1000
    return fresh.some((color) => asked.has(color)) ? 0 : 1
  }
  // The land of next turn counts.
  return 2 + Math.max(0, costOf(object.mana_cost) - lands - 1)
}

/** The cards of a search with the likely ones first; cards of one rank keep the order they were offered in. */
export function likelyFirst(
  ids: readonly ObjectId[],
  objects: ReadonlyMap<ObjectId, ObjectView | undefined>,
  { lands, hand }: SearchTable,
): ObjectId[] {
  const has = new Set(lands.flatMap(colorsOf))
  const asked = new Set<string>(hand.flatMap((card) => card.colors))
  const ranks = new Map(ids.map((id) => [id, rankOf(objects.get(id), has, asked, lands.length)] as const))
  return ids.toSorted((a, b) => (ranks.get(a) ?? 0) - (ranks.get(b) ?? 0))
}
