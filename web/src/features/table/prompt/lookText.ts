/** The rules and words of the prompts that look at the top of a library: a scry or surveil split and the order of the cards put back. */
import type { ObjectId, Zone } from '@/protocol/generated'

/** Where the cards a split sends away go: the bottom of the library (scry) or the graveyard (surveil). */
export type Away = 'bottom' | 'graveyard'

/** The engine's question about the cards looked at, as `ChooseCards` carries it. */
interface LookQuestion {
  min: number
  max: number
  text?: string | undefined
}

/** Whether a zone is a library. */
export const inLibrary = (zone: Zone | undefined): boolean => typeof zone === 'object' && 'Library' in zone

/**
 * Whether a choice of cards is the split of a scry (the cards looked at go to the bottom) or a surveil (to the
 * graveyard): any number of cards of a library, none to all of them, in the words of the engine's question. Anything
 * else, a search or a discard, is a plain choice of cards. `zones` holds the zone of each of the `total` cards on
 * offer; a card the view does not hold rules the split out.
 */
export function awayOf(
  { min, max, text }: LookQuestion,
  total: number,
  zones: readonly (Zone | undefined)[],
): Away | null {
  if (total < 1 || min !== 0 || max < total || zones.length !== total || !zones.every(inLibrary)) return null
  const words = text ?? ''
  if (/bottom of your library/iu.test(words)) return 'bottom'
  if (/into your graveyard/iu.test(words)) return 'graveyard'
  return null
}

/** The cards that stay on top and those sent away, each in the order looked at (the library's, top first). */
export function splitLooked(
  looked: readonly ObjectId[],
  away: ReadonlySet<ObjectId>,
): { top: ObjectId[]; away: ObjectId[] } {
  return { top: looked.filter((id) => !away.has(id)), away: looked.filter((id) => away.has(id)) }
}

/** Where the cards sent away lie. */
export function awayPile(away: Away): string {
  return away === 'bottom' ? 'on the bottom' : 'in the graveyard'
}

/** The keys of the split for a screen reader; `count` cards are numbered in the order looked at, the top card first. */
export function lookKeys(count: number): string {
  if (count <= 1) return 'Press 1 to move the card, then Confirm.'
  const range = count <= 9 ? `1 to ${count}` : '1 to 9, or 0,'
  return `Press ${range} to send that card to the other pile, the top card being 1.`
}

/** Which end of the library the cards of an order go to, from the engine's words ("Put the cards on the bottom ..."). */
export function pileOf(text: string): 'top' | 'bottom' {
  return /\bbottom\b/iu.test(text) ? 'bottom' : 'top'
}

/** The heading over the strip of cards being put in order. */
export function pileHeading(pile: 'top' | 'bottom'): string {
  return pile === 'top' ? 'Top of your library' : 'Bottom of your library'
}
