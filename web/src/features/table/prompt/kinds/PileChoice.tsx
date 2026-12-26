import { useRef } from 'react'
import type { ReactNode } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId, PileView } from '@/protocol/generated'
import { FOCUS_RING } from '../../cardSize'
import { usePreviewHandlers } from '../../usePreviewHandlers'
import { KeyHint } from '../KeyHint'
import { PromptLayout } from '../PromptLayout'
import { PromptPicture } from '../PromptPicture'
import type { PromptCardSize } from '../PromptCard'
import { TRAYS, traySize } from '../Trays'
import { pileCards } from '../pilesText'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'

/** On a phone two cards stand beside each other in each of the two trays. */
const PHONE_CARD = 'max-sm:[--card-w:min(4.75rem,calc(25vw_-_1.5rem))]'

/** A card of a pile: hover, a right click and a hold read it, a press is the pile's. */
function PileCard({ id, size }: { id: ObjectId; size: PromptCardSize }) {
  const object = usePlay((state) => state.objectsById[id])
  // The press goes on to the pile the card lies in.
  const { onFocus: _focus, onBlur: _blur, ...look } = usePreviewHandlers(id, () => undefined)
  return (
    <span {...look}>
      <PromptPicture object={object} size={size} className={PHONE_CARD} />
    </span>
  )
}

/**
 * The choice of one of two piles (Fact or Fiction): each pile is a tray with its cards, and a press anywhere on it takes
 * it. Y and 1 take the first, N and 2 the second; the clock takes the second, which has the focus.
 */
export function PileChoice({
  text,
  piles,
  onPick,
}: {
  text: ReactNode
  piles: readonly [PileView, PileView]
  onPick: (first: boolean) => void
}) {
  const objects = usePlay((state) => state.objectsById)
  const second = useRef<HTMLButtonElement>(null)
  useDefaultFocus(second)
  const pick = (first: boolean) => () => onPick(first)
  usePromptKeys({ y: pick(true), n: pick(false), 1: pick(true), 2: pick(false) })
  const size = traySize(Math.max(...piles.map((pile) => pile.cards.length + (pile.hidden ?? 0))))
  return (
    <PromptLayout
      text={text}
      choices={
        <div
          role="group"
          aria-label="Piles"
          data-slot="pile-choice"
          className={cn(TRAYS, 'p-0.5 max-h-[max(9rem,calc(var(--sheet-max,40rem)_-_4rem))]')}
        >
          {piles.map((pile, at) => (
            <button
              key={at}
              ref={at === 1 ? second : undefined}
              type="button"
              data-answer={at === 0 ? 'yes' : 'no'}
              aria-label={`Take pile ${at + 1}: ${pileCards(pile, (id) => objects[id]?.name)}`}
              aria-keyshortcuts={String(at + 1)}
              onClick={pick(at === 0)}
              className={cn(
                'flex min-w-0 cursor-pointer flex-col gap-1.5 rounded-md border border-border-strong bg-muted/40 p-1.5 text-left hover:border-primary hover:bg-accent',
                FOCUS_RING,
              )}
            >
              <span className="flex flex-wrap content-start gap-2 max-sm:gap-1">
                {pile.cards.map((id) => (
                  <PileCard key={id} id={id} size={size} />
                ))}
                {Array.from({ length: pile.hidden ?? 0 }, (_, place) => (
                  <PromptPicture
                    key={`hidden-${place}`}
                    object={undefined}
                    size={size}
                    className={PHONE_CARD}
                  />
                ))}
                {pile.cards.length + (pile.hidden ?? 0) === 0 ? (
                  <span className="p-1 text-sm text-muted-foreground">No cards</span>
                ) : null}
              </span>
              <span className="sticky bottom-0 mt-auto flex min-h-9 items-center justify-center gap-2 rounded-md border border-border-strong bg-card text-sm font-medium">
                Take this pile
                <KeyHint>{String(at + 1)}</KeyHint>
              </span>
            </button>
          ))}
        </div>
      }
    />
  )
}
