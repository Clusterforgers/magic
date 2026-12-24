import { useMemo, useRef } from 'react'
import type { CSSProperties } from 'react'
import { Button } from '@/components/ui/button'
import type { ObjectId } from '@/protocol/generated'
import { usePreviewHandlers } from '../usePreviewHandlers'
import { ChoiceAnchorContext } from './choiceAnchor'
import { useJustOpened } from './carryOver'
import { useOverlayRoom } from './choiceOverlay'
import { KeyHint } from './KeyHint'
import { PromptLayout } from './PromptLayout'
import { PromptPicture } from './PromptPicture'
import { aloneCardPx } from './trays'
import { useObjects } from './useCombatNames'
import { useDefaultFocus, usePromptKeys } from './usePromptKeys'

/**
 * A scry or a surveil of one card: the card large and its two answers, one press. The answers say what happens to the
 * card, so no Confirm follows. Keep has the focus: it is what the response clock would answer.
 */
export function OneLooked({
  id,
  asker,
  away,
  onAnswer,
}: {
  id: ObjectId
  /** The card that asks. */
  asker: string
  /** What sending it away says after the card's name: "to the bottom", "to the graveyard". */
  away: string
  /** Whether the card goes away. */
  onAnswer(away: boolean): void
}) {
  const [card] = useObjects(useMemo(() => [id], [id]))
  const root = useRef<HTMLSpanElement>(null)
  const keep = useRef<HTMLButtonElement>(null)
  const room = useOverlayRoom()
  const preview = usePreviewHandlers(id)
  useDefaultFocus(keep)
  const justOpened = useJustOpened()
  const say = (goes: boolean) => (): void => {
    if (!justOpened()) onAnswer(goes)
  }
  usePromptKeys({ k: say(false), s: say(true) })
  const name = card?.name ?? 'the card'
  return (
    <PromptLayout
      cards
      text={
        <>
          {`${asker}: Keep this card on top, or send it ${away}?`}
          <span className="sr-only">{` ${name}. K keeps it on top, S sends it ${away}.`}</span>
        </>
      }
      choices={
        <ChoiceAnchorContext value={root}>
          <span
            ref={root}
            data-slot="one-looked"
            data-card={id}
            onPointerEnter={preview.onPointerEnter}
            onPointerLeave={preview.onPointerLeave}
            style={{ '--card-w': `${aloneCardPx(room)}px` } as CSSProperties}
            className="mx-auto grid"
          >
            <PromptPicture
              object={card}
              size="normal"
              className="[--card-h:calc(var(--card-w)*7/5)]! [--card-w:inherit]!"
            />
          </span>
        </ChoiceAnchorContext>
      }
    >
      <Button ref={keep} className="h-10 px-4" aria-keyshortcuts="K" onClick={say(false)}>
        <span>
          Keep <span className="sr-only">{name} </span>on top
        </span>
        <KeyHint>K</KeyHint>
      </Button>
      <Button
        variant="outline"
        className="h-10 px-4"
        aria-keyshortcuts="S"
        onClick={say(true)}
      >
        <span>
          Send <span className="sr-only">{name} </span>
          {away}
        </span>
        <KeyHint>S</KeyHint>
      </Button>
    </PromptLayout>
  )
}
