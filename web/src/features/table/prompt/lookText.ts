/** The rules and words of the prompts that split cards into two trays (scry, surveil, two piles) and of the order of the cards put back. */
import type { ObjectId, Zone } from '@/protocol/generated'
import { countOf } from './combatText'
import { splitWords } from './trays'

/** The engine's question about the cards, as `ChooseCards` carries it. */
interface LookQuestion {
  min: number
  max: number
  text?: string | undefined
}

/** A question that splits cards in two: where they stay and go, and the words of its answers. */
export interface Split {
  /** The name of the tray the cards start in. */
  stay: string
  /** The name of the tray of the cards the answer lists. */
  go: string
  /** The tray they go to stands first: the first of two piles. */
  goFirst?: boolean
  /** What sending a lone card away says after its name ("to the bottom"); left out where one card is split like several. */
  alone?: string
  /** What Confirm does with `going` cards of `total`. */
  confirm(going: number, total: number): string
}

/** The heading of the pile that stays on a library. */
export const TOP_PILE = 'On top'

/** The split of a scry whose cards for the bottom are asked first. */
export const SCRY_SPLIT: Split = {
  stay: TOP_PILE,
  go: 'On the bottom',
  alone: 'to the bottom',
  confirm: (going, total) => splitWords(going, total, 'on the bottom'),
}

/** The split of a surveil. */
export const SURVEIL_SPLIT: Split = {
  stay: TOP_PILE,
  go: 'In the graveyard',
  alone: 'to the graveyard',
  confirm: (going, total) => splitWords(going, total, 'in the graveyard'),
}

const PILES = (go: string, stay: string): Split => ({
  stay,
  go,
  goFirst: true,
  confirm: (going, total) => `Make piles of ${going} and ${total - going}`,
})

/** Whether a zone is a library. */
export const inLibrary = (zone: Zone | undefined): boolean => typeof zone === 'object' && 'Library' in zone

/** The two piles a question of the engine separates cards into (`fe1n_piles.rs`, `r112_piles.rs`), or null. */
function pilesOf(words: string): Split | null {
  if (!/^Separate (?:the cards )?into/iu.test(words)) return null
  if (/the cards of the face-down pile/iu.test(words)) return PILES('Face-down pile', 'Face-up pile')
  if (/the cards of the first pile/iu.test(words)) return PILES('Pile 1', 'Pile 2')
  const named = /the cards of the pile "([^"]+)"/iu.exec(words)?.[1]
  return named === undefined ? null : PILES(named, 'The rest')
}

/**
 * The split a choice of cards is: a scry (the cards looked at go to the bottom), a surveil (to the graveyard) or two
 * piles, any number of the cards, none to all of them, in the words of the engine's question. Anything else, a search
 * or a discard, is a plain choice of cards. `zones` holds the zone of each of the `total` cards on offer; what looks at
 * a library is no split where the view does not hold one of its cards.
 */
export function splitOf(
  { min, max, text }: LookQuestion,
  total: number,
  zones: readonly (Zone | undefined)[],
): Split | null {
  if (total < 1 || min !== 0 || max < total) return null
  const words = text ?? ''
  const piles = pilesOf(words)
  if (piles !== null) return piles
  if (zones.length !== total || !zones.every(inLibrary)) return null
  if (/bottom of your library/iu.test(words)) return SCRY_SPLIT
  if (/into your graveyard/iu.test(words)) return SURVEIL_SPLIT
  return null
}

/** The cards that stay and those sent away, each in the order looked at (the library's, top first). */
export function splitLooked(
  looked: readonly ObjectId[],
  away: ReadonlySet<ObjectId>,
): { top: ObjectId[]; away: ObjectId[] } {
  return { top: looked.filter((id) => !away.has(id)), away: looked.filter((id) => away.has(id)) }
}

/** The sentence of the split when the card gave no words. */
export function splitTitle(split: Split, total: number): string {
  return `Choose which of the ${countOf(total, 'card')} go here: ${split.go.toLowerCase()}.`
}

/** What a screen reader hears once the player moved something: "On top: 2 cards. In the graveyard: 1 card." */
export function lookProgress(staying: number, going: number, split: Split): string {
  return `${split.stay}: ${countOf(staying, 'card')}. ${split.go}: ${countOf(going, 'card')}.`
}

/** The keys of the split for a screen reader; `count` cards are numbered in the order looked at, the top card first. */
export function lookKeys(count: number): string {
  const range = count <= 1 ? '1' : count <= 9 ? `1 to ${count}` : '1 to 9, or 0,'
  return `Press ${range} to send that card to the other tray and back.`
}

/** Which end of the library the cards of an order go to, from the engine's words ("Put the cards on the bottom ..."). */
export function pileOf(text: string): 'top' | 'bottom' {
  return /\bbottom\b/iu.test(text) ? 'bottom' : 'top'
}

/** The result of the order in one line, from the top down: "Top of your library: A, then B, then C." */
export function orderPreview(names: readonly string[], pile: 'top' | 'bottom'): string {
  const head = pile === 'top' ? 'Top of your library' : 'Bottom of your library, top to bottom'
  return `${head}: ${names.join(', then ')}.`
}
