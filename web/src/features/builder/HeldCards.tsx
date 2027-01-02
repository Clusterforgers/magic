import { Button } from '@/components/ui/button'
import type { CardHit, DeckZone } from '@/protocol/generated'
import type { Draft, Line } from './deckEdit'

interface HeldCardsProps {
  /** The names of the cards still held when the last game ended, as the table showed them. */
  names: readonly string[]
  draft: Draft
  onPreview: (card: CardHit, opener: HTMLElement) => void
  /** Takes one copy out of its zone. */
  onTakeOut: (zone: DeckZone, oracleId: string) => void
  /** Puts the list away. */
  onSeen: () => void
}

/** The lines of the main deck that `names` speak of, once each; a card of several faces is named by its front. */
export function heldLines(names: readonly string[], draft: Draft): Line[] {
  return draft.lines
    .filter(
      ({ zone, card }) =>
        zone === 'main' && names.some((name) => card.name === name || card.name.startsWith(`${name} // `)),
    )
    .sort((a, b) => a.card.name.localeCompare(b.card.name, 'en'))
}

/**
 * The cards that did nothing in the last game with this deck: still in the player's hand when it ended, each with its
 * preview and the way out of the deck. The game tells only its own player, in the tab it was played in.
 */
export function HeldCards({ names, draft, onPreview, onTakeOut, onSeen }: HeldCardsProps) {
  const lines = heldLines(names, draft)
  if (lines.length === 0) return null
  return (
    <section
      aria-label="Still in your hand when your last game ended"
      data-slot="idle-cards"
      className="grid gap-2 rounded-lg border px-3 py-2 text-sm"
    >
      <div className="flex items-center justify-between gap-2">
        <h3 className="font-semibold">Still in your hand when your last game ended</h3>
        <Button type="button" variant="ghost" size="sm" onClick={onSeen}>
          Done
        </Button>
      </div>
      <ul className="grid gap-x-6 gap-y-1 sm:grid-cols-2">
        {lines.map(({ zone, card }) => (
          <li key={card.oracle_id} className="flex min-w-0 items-center justify-between gap-2">
            <button
              type="button"
              aria-haspopup="dialog"
              title={card.name}
              onClick={(event) => onPreview(card, event.currentTarget)}
              className="min-h-6 min-w-0 truncate rounded-sm text-left underline-offset-4 hover:underline pointer-coarse:min-h-11"
            >
              {card.name}
            </button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-label={`Take out ${card.name}`}
              onClick={() => onTakeOut(zone, card.oracle_id)}
            >
              Take out
            </Button>
          </li>
        ))}
      </ul>
    </section>
  )
}
