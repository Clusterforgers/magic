/** The piles of the pile prompt (`R509BlockPiles`): toggling a creature in a pile within its limit, and the words. */
import type { ObjectId, PileView } from '@/protocol/generated'

/** The piles with `creature` put into pile `at`, or taken out of it; a creature already in `most` piles joins no more. */
export function togglePile(
  piles: readonly ObjectId[][],
  at: number,
  creature: ObjectId,
  most: number,
): ObjectId[][] {
  const inPile = piles[at]?.includes(creature) ?? false
  const count = piles.filter((pile) => pile.includes(creature)).length
  if (!inPile && count >= most) return piles.map((pile) => [...pile])
  return piles.map((pile, place) => {
    if (place !== at) return [...pile]
    return inPile ? pile.filter((id) => id !== creature) : [...pile, creature]
  })
}

/** Every pile empty, one for each attacker. */
export function emptyPiles(attackers: number): ObjectId[][] {
  return Array.from({ length: attackers }, () => [])
}

/** "Pile 2: Wall, Ogre" or "Pile 2: empty". */
export function pileWords(at: number, names: readonly string[]): string {
  return `Pile ${at + 1}: ${names.length === 0 ? 'empty' : names.join(', ')}`
}

/** The confirming button; the window says what each pile holds, so its words keep one length while piles fill. */
export function confirmPilesLabel(piles: readonly ObjectId[][]): string {
  return piles.every((pile) => pile.length === 0) ? 'Confirm empty piles' : 'Confirm piles'
}

/** The cards of a pile that is taken or left: "Opt, Forest", "Opt, 2 face-down cards", "no cards". */
export function pileCards(pile: PileView, nameOf: (id: ObjectId) => string | undefined): string {
  const hidden = pile.hidden ?? 0
  const words = pile.cards.map((id) => nameOf(id) ?? 'a card')
  if (hidden > 0) words.push(hidden === 1 ? '1 face-down card' : `${hidden} face-down cards`)
  return words.length === 0 ? 'no cards' : words.join(', ')
}
