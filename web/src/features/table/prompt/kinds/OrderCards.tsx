import { useLayoutEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useGame } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { cardPlaceWords, ORDER_KEYS, orderSentence, orderTitle } from '../cardsText'
import { numberKey } from '../choiceText'
import { pileHeading, pileOf } from '../lookText'
import { moved, putFirst } from '../orderText'
import { takeOrder } from '../putOrder'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { Tray, TrayCard, TRAYS, traySize } from '../Trays'
import { placeCaption } from '../trayWords'
import type { PromptComponent } from '../types'
import { useNamedCards } from '../useNamedCards'
import { usePromptKeys } from '../usePromptKeys'
import { arrowMoves, moveButton, useKeptFocus } from '../useTrayMoves'

/**
 * OrderCards: the cards of a scry, a put-back or a bottoming, as pictures in a strip the player puts in order, the card
 * nearest the top of the library first (left). A press on a card puts it first; the buttons beside each card move it one place toward the top or the
 * bottom; Alt with the arrow keys does the same from the focused card and a number key goes to the card at that place.
 * A moved card keeps focus on the button pressed. Original order puts the list back and Confirm sends every card once, the
 * top of the list first. The server's answer at the deadline is the order offered.
 */
export const OrderCardsPrompt: PromptComponent<'OrderCards'> = ({ options }) => {
  const { answer } = usePrompt()
  const { session } = useGame()
  // The cards of a put-back pressed in an order are in it already (`putOrder.ts`): the question is answered unseen.
  const [known] = useState(() => takeOrder(session, options.source, options.cards))
  useLayoutEffect(() => {
    if (known !== null) answer({ OrderCards: known })
  }, [known, answer])
  return known === null ? <OrderPiles options={options} /> : null
}

/** The cards in a strip the player puts in order. */
const OrderPiles: PromptComponent<'OrderCards'> = ({ options }) => {
  const { answer } = usePrompt()
  const cards = options.cards
  const count = cards.length
  const { asker, objectOf, nameOf } = useNamedCards(options.source, cards)

  // The card at each place of the list, top first.
  const [shown, setShown] = useState<readonly ObjectId[]>(cards)
  const { root: list, keep } = useKeptFocus<HTMLOListElement>(shown)
  const [note, setNote] = useState<string | null>(null)

  const put = (id: ObjectId, next: readonly ObjectId[], button: string): void => {
    keep(moveButton(id, button))
    setShown(next)
    setNote(`${nameOf(id)} is now ${cardPlaceWords(next.indexOf(id), count)}.`)
  }
  const move = (id: ObjectId, by: -1 | 1): void => {
    const place = shown.indexOf(id)
    if (shown[place + by] !== undefined) put(id, moved(shown, place, by), by === -1 ? 'up' : 'down')
  }
  // A number key goes to the card at that place, on its first button that works.
  const goTo = (place: number): void => {
    const id = shown[place]
    if (id === undefined) return
    const buttons = list.current?.querySelectorAll<HTMLButtonElement>(`button[data-card="${id}"]`)
    const target =
      buttons === undefined ? undefined : [...buttons].find((b) => b.getAttribute('aria-disabled') !== 'true')
    target?.focus()
  }
  usePromptKeys(
    Object.fromEntries(shown.slice(0, 10).map((_, place) => [numberKey(place) ?? '', () => goTo(place)])),
  )

  const unchanged = shown.every((id, place) => id === cards[place])
  const words = options.text ?? ''
  const pile = pileOf(words)
  const sentence = orderSentence(asker, words === '' ? orderTitle(count) : words, null)
  const size = traySize(count)
  return (
    <PromptLayout
      text={
        <>
          {sentence}
          <span className="sr-only"> {note ?? ORDER_KEYS}</span>
        </>
      }
      choices={
        // What the question, the buttons and the clock leave of a phone's sheet is the tray's.
        <div className={cn(TRAYS, 'max-h-[max(9rem,calc(var(--sheet-max,40rem)_-_6.5rem))]')}>
          <Tray
            name={pileHeading(pile)}
            count={count}
            slot="order-tray"
            size={size}
            hint={count < 2 ? undefined : 'Press a card to put it first'}
          >
            <ol
              ref={list}
              aria-label={`${pileHeading(pile)}, the first nearest the top of your library`}
              data-slot="card-order"
              data-pile={pile}
              onKeyDown={arrowMoves(move)}
              className="flex flex-wrap content-start gap-2"
            >
              {shown.map((id, place) => (
                <TrayCard
                  key={id}
                  id={id}
                  object={objectOf(id)}
                  label={nameOf(id)}
                  size={size}
                  place={place}
                  count={count}
                  caption={placeCaption(place, count, pile === 'top')}
                  act={`Put ${nameOf(id)} first`}
                  move="first"
                  still={place === 0}
                  onPress={() => put(id, putFirst(shown, place), 'first')}
                  onShift={move}
                />
              ))}
            </ol>
          </Tray>
        </div>
      }
    >
      <Button
        className="h-9 px-4"
        aria-label="Confirm order: Put back in this order"
        onClick={() => answer({ OrderCards: [...shown] })}
      >
        Put back in this order
      </Button>
      <Button
        variant="outline"
        className="h-9 px-4 disabled:invisible"
        disabled={unchanged}
        onClick={() => {
          setShown(cards)
          setNote(null)
        }}
      >
        Original order
      </Button>
    </PromptLayout>
  )
}
