import { memo, useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { SIZE } from './cardSize'
import { givesNow } from './manaMade'
import type { Gives } from './manaMade'
import { ManaMade } from './ManaMade'

// The compact symbol of a card face: a 14 px disc whose letter keeps the 12 px floor, whatever the card's size.
const SYMBOL = SIZE.compact.pip

/** The preview's row for what a tap of a permanent gives (`tapsFor`): "Taps for" and the symbols, in words to a screen reader. */
export function ManaPreviewLine({ gives }: { gives: Gives }) {
  return (
    <div data-slot="preview-mana" className="contents">
      <dt className="text-muted-foreground">Taps for</dt>
      <dd>
        <ManaMade gives={gives} sizeClass="size-4 text-xs" words />
      </dd>
    </div>
  )
}

/**
 * What one tap of a card gives, as a few small symbols in its bottom left corner (the artist line of a picture, clear
 * of the art and the rules text): only on a permanent the seat may tap for mana now, so a tapped land, an opponent's
 * land and a card in a hand draw nothing. Decoration without a pointer; the preview says the same in words.
 */
export const ManaStrip = memo(function ManaStrip({ id }: { id: ObjectId }) {
  const object = usePlay((state) => state.objectsById[id])
  const seat = usePlay((state) => state.seat)
  const gives = useMemo(() => (object === undefined ? null : givesNow(object, seat)), [object, seat])
  if (gives === null) return null
  return (
    <span
      aria-hidden="true"
      data-slot="mana-strip"
      className="pointer-events-none absolute bottom-[1.5%] left-[3%] z-10 flex max-w-[90%] overflow-hidden rounded-full bg-background/75 px-0.5 py-px"
    >
      <ManaMade gives={gives} sizeClass={SYMBOL} className="flex-nowrap gap-x-0.5" />
    </span>
  )
})
