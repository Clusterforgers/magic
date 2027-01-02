/**
 * Cards put on the library in any order are one question with the choice of them: the order of the presses is the order
 * they lie in, and the rest of looked-at cards goes as it lies unless the player asks to order it. The question of the
 * order that follows is answered with that.
 */
import type { ObjectId } from '@/protocol/generated'
import { ordinal } from './orderText'

/** What a session said of an order that is still to be asked: the cards as pressed, or that the rest stays as it lies. */
interface Said {
  source: ObjectId
  cards: readonly ObjectId[] | 'as they lie'
  at: number
}

const said = new WeakMap<object, Said>()

/** How long an order is kept, in ms: its question follows at once, and a later one is another. */
export const KEPT_FOR = 10_000

/** Which end of the library several cards of the hand chosen by the question `text` go to in any order, null for other questions. */
export function putsInOrder(text: string, most: number): 'top' | 'bottom' | null {
  if (most < 2) return null
  if (/from your hand on top of your library in any order/iu.test(text)) return 'top'
  return /cards in your hand to put on the bottom of the library/iu.test(text) ? 'bottom' : null
}

/** Whether two or more cards that the choice `text` leaves of `total` go to the bottom in an order the card leaves open. */
export const ordersRest = (text: string, card: string, most: number, total: number): boolean =>
  total - most > 1 &&
  /\bthe rest go on the bottom\b/iu.test(text) &&
  /\bthe rest on the bottom of your library in any order\b/iu.test(card)

/** Keeps what the seat of `session` said of the order `source` asks for next. */
export function keepOrder(session: object, source: ObjectId, cards: Said['cards']): void {
  said.set(session, { source, cards, at: performance.now() })
}

/** The order kept for `cards` of `source`, null where nothing was said of them. It is given once. */
export function takeOrder(session: object, source: ObjectId, cards: readonly ObjectId[]): ObjectId[] | null {
  const kept = said.get(session)
  said.delete(session)
  if (kept === undefined || kept.source !== source || performance.now() - kept.at > KEPT_FOR) return null
  if (kept.cards === 'as they lie') return [...cards]
  if (kept.cards.length !== cards.length) return null
  return kept.cards.every((id) => cards.includes(id)) ? [...kept.cards] : null
}

/** What a card pressed at `place` says: its place in short, and aloud when it is drawn. */
export function pressedNote(end: 'top' | 'bottom', place: number): { label: string; words: string } {
  const label = ordinal(place + 1)
  return { label, words: end === 'bottom' ? label : `Drawn ${place === 0 ? 'first' : label}` }
}
