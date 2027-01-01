/** A precon as a deck of the player's own. */
import type { DeckBody, PreconView } from '@/protocol/generated'

/** The body that stores `view` as a deck under the precon's name: every card the server knows, in the art the precon has. */
export const deckOfPrecon = ({ precon, boards }: PreconView): DeckBody => ({
  name: precon.name,
  format: precon.format,
  notes: '',
  cards: boards.flatMap(({ board, cards }) =>
    cards.flatMap(({ card, count, printing_id }) =>
      card === null ? [] : [{ zone: board, oracle_id: card.oracle_id, printing_id, count }],
    ),
  ),
})
