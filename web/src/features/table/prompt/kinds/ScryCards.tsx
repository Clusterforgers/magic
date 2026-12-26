import { useMemo, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { CardsOptions, ObjectId } from '@/protocol/generated'
import { distinctCards } from '../cardsText'
import { numberKey } from '../choiceText'
import { awayPile, lookKeys, splitLooked } from '../lookText'
import type { Away } from '../lookText'
import { usePrompt } from '../PromptContext'
import { PromptCard } from '../PromptCard'
import { PromptLayout } from '../PromptLayout'
import { ChoiceAnchorContext } from '../choiceAnchor'
import { Tray, TRAYS, traySize } from '../Trays'
import { confirmTrays, TRAY_HINT, TRAY, trayQuestion } from '../trayWords'
import { useRestingPreview } from '../restingPreview'
import { useNamedCards } from '../useNamedCards'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'
import { useKeptFocus } from '../useTrayMoves'

/** The cards of a tray, under the line that holds the places of cards in order. */
const ROW = 'flex flex-wrap content-start gap-2 pt-5'

/**
 * The split of a scry or a surveil: the cards looked at, as pictures numbered from the top of the library, in two
 * trays (`Trays.tsx`), the cards that stay on top and the cards that go away (the bottom of the library, or the
 * graveyard). A click, Enter, Space or the card's number moves a card to the other tray; Confirm says what it does.
 * Confirm answers the cards that go away, in the order looked at, the `ChooseCards` answer the engine expects; the
 * order of each pile is asked next, as an `OrderCards`. The server's answer at the deadline is none of them, so
 * everything stays on top.
 */
export function ScryCards({ options, kind }: { options: CardsOptions; kind: Away }) {
  const { answer } = usePrompt()
  const looked = useMemo(() => distinctCards(options.from), [options.from])
  const { asker, nameOf } = useNamedCards(options.source, looked)
  const [away, setAway] = useState<ReadonlySet<ObjectId>>(() => new Set())
  const first = useRef<HTMLButtonElement>(null)
  useDefaultFocus(first)
  const { root: piles, keep } = useKeptFocus<HTMLDivElement>(away)
  // The last card pressed (else the first) rests large at the side; the card under the pointer replaces it while hovered.
  const [lastPressed, setLastPressed] = useState<ObjectId | null>(null)
  const { restore } = useRestingPreview(lastPressed === null ? looked.slice(0, 1) : [lastPressed], piles)
  const press = (id: ObjectId, byKey = false): void => {
    if (!byKey) keep(`button[data-candidate="${id}"]`)
    setLastPressed(id)
    setAway((now) => {
      const next = new Set(now)
      if (!next.delete(id)) next.add(id)
      return next
    })
  }
  usePromptKeys(
    Object.fromEntries(
      looked.slice(0, 10).map((id, place) => [numberKey(place) ?? '', () => press(id, true)]),
    ),
  )

  const split = splitLooked(looked, away)
  const text = (
    <>
      {`${asker}: ${trayQuestion(looked.map(nameOf), kind)}`}
      <span className="sr-only"> {lookKeys(looked.length)}</span>
    </>
  )
  const size = traySize(looked.length)
  const card = (id: ObjectId) => {
    const place = looked.indexOf(id)
    return (
      <PromptCard
        key={id}
        ref={place === 0 ? first : undefined}
        id={id}
        label={`${nameOf(id)}, ${away.has(id) ? awayPile(kind) : 'on top'}, card ${place + 1} of ${looked.length}`}
        size={size}
        chosen={away.has(id)}
        marked={false}
        closed={false}
        tabbable
        hotkey={numberKey(place)}
        onPress={press}
      />
    )
  }
  const does = confirmTrays(split.top.length, split.away.length, kind)
  return (
    <PromptLayout
      text={text}
      choices={
        <ChoiceAnchorContext value={piles}>
          <div
            ref={piles}
            data-slot="look-piles"
            onPointerOut={restore}
            className={cn(TRAYS, 'max-h-[max(9rem,calc(var(--sheet-max,40rem)_-_6.5rem))]')}
          >
            <Tray name={TRAY.top} count={split.top.length} slot="look-top" size={size} hint={TRAY_HINT}>
              <div className={ROW}>{split.top.map(card)}</div>
            </Tray>
            <Tray name={TRAY[kind]} count={split.away.length} slot="look-away" size={size} hint={TRAY_HINT}>
              <div className={ROW}>{split.away.map(card)}</div>
            </Tray>
          </div>
        </ChoiceAnchorContext>
      }
    >
      <Button
        className="h-9 px-4"
        aria-label={`Confirm: ${does}`}
        onClick={() => answer({ ChooseCards: split.away })}
      >
        {does}
      </Button>
    </PromptLayout>
  )
}
