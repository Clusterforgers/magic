/**
 * Cards put on top of the library in any order are one question: the order of the presses is the order they lie in, the
 * first pressed on top, so the question of the order that follows is answered with it.
 */
import type { ObjectId } from '@/protocol/generated'
import { ordinal } from './orderText'

/** The cards each session put back last, until the question of their order comes. */
const putBack = new WeakMap<object, { source: ObjectId; cards: readonly ObjectId[] }>()

/** Whether the question `text` chooses several cards of the hand that go on top of the library in any order. */
export const putsInOrder = (text: string, most: number): boolean =>
  most > 1 && /from your hand on top of your library in any order/iu.test(text)

/** Keeps the order in which `cards` were pressed for the question of `source` that follows. */
export function keepOrder(session: object, source: ObjectId, cards: readonly ObjectId[]): void {
  putBack.set(session, { source, cards })
}

/** The order kept for `cards` of `source`, null where they are not the cards just put back. It is given once. */
export function takeOrder(session: object, source: ObjectId, cards: readonly ObjectId[]): ObjectId[] | null {
  const kept = putBack.get(session)
  putBack.delete(session)
  if (kept === undefined || kept.source !== source || kept.cards.length !== cards.length) return null
  return kept.cards.every((id) => cards.includes(id)) ? [...kept.cards] : null
}

/** What a card pressed at `place` says at its foot: when it is drawn. */
export const drawnWords = (place: number): string =>
  place === 0 ? 'Drawn first' : `Drawn ${ordinal(place + 1)}`
