import type { CardsTotal, ObjectId } from '@/protocol/generated'

/** What a total counts that is no sum of numbers on the cards, as its words begin. */
const COUNTED: Partial<Record<string, string>> = { cards: 'Cards', 'card types': 'Card types' }

/** The value of a card on offer under a total; 0 for a card the options do not list. */
function valueOf(from: readonly ObjectId[], total: CardsTotal, id: ObjectId): number {
  const at = from.indexOf(id)
  return at < 0 ? 0 : (total.values[at] ?? 0)
}

/** How many different kinds the bits of `kinds` name together. */
function kindsAmong(kinds: readonly number[]): number {
  let bits = kinds.reduce((seen, kind) => seen | kind, 0)
  let count = 0
  for (; bits !== 0; bits &= bits - 1) count += 1
  return count
}

/** The values of the chosen cards added up, or the different kinds among them where the total counts those. */
export function chosenSum(from: readonly ObjectId[], total: CardsTotal, chosen: readonly ObjectId[]): number {
  const { kinds } = total
  if (kinds !== undefined) return kindsAmong(chosen.map((id) => kinds[from.indexOf(id)] ?? 0))
  return chosen.reduce((sum, id) => sum + valueOf(from, total, id), 0)
}

/** The cards not chosen that would take the chosen ones over the total; none without a total or under a least one. */
export function overTotal(
  from: readonly ObjectId[],
  total: CardsTotal | null | undefined,
  chosen: readonly ObjectId[],
): Set<ObjectId> {
  const shut = new Set<ObjectId>()
  if (total == null || total.least === true) return shut
  const sum = chosenSum(from, total, chosen)
  for (const id of from) {
    if (!chosen.includes(id) && sum + valueOf(from, total, id) > total.most) shut.add(id)
  }
  return shut
}

/**
 * Whether the chosen cards fit the total: within the most, making it when the total is exact, reaching it when it is the
 * least; no card at all where the total lets nothing be chosen instead, and always without one.
 */
export function fitsCardsTotal(
  from: readonly ObjectId[],
  total: CardsTotal | null | undefined,
  chosen: readonly ObjectId[],
): boolean {
  if (total == null || (total.or_none === true && chosen.length === 0)) return true
  const sum = chosenSum(from, total, chosen)
  if (total.least === true) return sum >= total.most
  return total.exact === true ? sum === total.most : sum <= total.most
}

/**
 * "Total power 3 of at most 4." for a choice with a total, "Total mana value 2 of exactly 3." for an exact one, "Card types
 * 3 of at least 4, or choose none." for a least one that lets nothing be chosen instead; empty without one.
 */
export function cardsTotalWords(
  from: readonly ObjectId[],
  total: CardsTotal | null | undefined,
  chosen: readonly ObjectId[],
): string {
  if (total == null) return ''
  const bound = total.exact === true ? 'exactly' : total.least === true ? 'at least' : 'at most'
  const named = COUNTED[total.stat] ?? `Total ${total.stat}`
  const none = total.or_none === true ? ', or choose none' : ''
  return `${named} ${chosenSum(from, total, chosen)} of ${bound} ${total.most}${none}.`
}
