/** The deck this tab's last game was played with, and the cards its player still held at the end, for the builder. */
import { isRecord, isText } from '@/net/check'
import { playedSeat } from '@/play/store'
import type { PlayStore } from '@/play/store'
import type { StateView } from '@/protocol/generated'

const KEY = 'magic.playedDeck'

/** A deck as a game was asked to take it. */
export interface PlayedDeck {
  /** A stored deck's id or `precon:<code>`. */
  id: string
  name: string
}

interface Played {
  game: string
  deck: PlayedDeck
  /** The names of the cards left in hand, lands aside; empty until the game has ended. */
  held: string[]
}

function read(): Played | null {
  try {
    const kept: unknown = JSON.parse(window.sessionStorage.getItem(KEY) ?? 'null')
    if (!isRecord(kept) || !isText(kept.game) || !isRecord(kept.deck) || !Array.isArray(kept.held))
      return null
    const { id, name } = kept.deck
    if (!isText(id) || !isText(name)) return null
    return { game: kept.game, deck: { id, name }, held: kept.held.filter(isText) }
  } catch {
    return null
  }
}

function keep(played: Played): void {
  try {
    window.sessionStorage.setItem(KEY, JSON.stringify(played))
  } catch {
    // The end of the game offers no way to the deck then.
  }
}

/** Notes the deck `game` is played with. */
export const notePlayedDeck = (game: string, { id, name }: PlayedDeck): void =>
  keep({ game, deck: { id, name }, held: [] })

/** A stored deck, or a precon: the decks with cards to change. */
const CHANGEABLE = /^(?:precon:.+|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$/i

/** The deck of `game`, when this tab chose it and it is one with cards to change. */
export function playedDeck(game: string): PlayedDeck | null {
  const played = read()
  return played?.game === game && CHANGEABLE.test(played.deck.id) ? played.deck : null
}

/** The names of the cards `seat` holds in `view`, lands aside, each as often as it is held. */
export function heldCards(view: StateView, seat: number): string[] {
  const hand = view.players.find((player) => player.seat === seat)?.hand.cards ?? []
  return hand.flatMap((id) => {
    const card = view.objects.find((object) => object.id === id)
    return card === undefined || card.types.includes('Land') ? [] : [card.name]
  })
}

/** Notes what the player of `game` still held when it ended. */
export function noteHeld(game: string, held: string[]): void {
  const played = read()
  if (played?.game === game) keep({ ...played, held })
}

const isOut = (view: StateView, seat: number): boolean =>
  view.players.some((player) => player.seat === seat && player.lost !== null)

/**
 * Notes what the player of `game` held as their seat went out of a game that may play on without them: their cards leave
 * the game with them (CR 800.4a), so the hand is the one of the state before. Returns what ends the watch.
 */
export function watchHeld(game: string, store: PlayStore): () => void {
  return store.subscribe((next, prev) => {
    const seat = playedSeat(next)
    if (seat === null || next.view === null || prev.view === null || next.view === prev.view) return
    if (!isOut(next.view, seat) || isOut(prev.view, seat)) return
    const left = heldCards(next.view, seat)
    noteHeld(game, left.length > 0 ? left : heldCards(prev.view, seat))
  })
}

/** Notes what `seat` holds at the end of `game`; a seat that went out before the end holds nothing any more. */
export function noteHeldAtEnd(game: string, view: StateView, seat: number): void {
  const held = heldCards(view, seat)
  if (held.length > 0 || !isOut(view, seat)) noteHeld(game, held)
}

/** The cards still held when the last game with the stored deck `deckId` ended for its player; empty when another deck came after. */
export function heldWith(deckId: string): string[] {
  const played = read()
  return played?.deck.id === deckId ? played.held : []
}

/** Forgets what was held, once the player has looked at it. */
export function forgetHeld(): void {
  const played = read()
  if (played !== null) keep({ ...played, held: [] })
}
