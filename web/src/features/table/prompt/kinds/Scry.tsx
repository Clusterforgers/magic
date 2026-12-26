import { useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { cardPlaceWords } from '../cardsText'
import { numberKey } from '../choiceText'
import { pileOfCard, crossed, isStart, placed, scryKeys, shifted, startPiles } from '../scryPiles'
import type { PileName, Piles } from '../scryPiles'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { Tray, TrayCard, TRAYS, traySize } from '../Trays'
import { confirmTrays, TRAY_HINT, placeCaption, TRAY, trayQuestion } from '../trayWords'
import type { PromptComponent } from '../types'
import { useNamedCards } from '../useNamedCards'
import { usePromptKeys } from '../usePromptKeys'
import { arrowMoves, moveButton, useKeptFocus } from '../useTrayMoves'

/**
 * Scry: the cards looked at in two trays (`Trays.tsx`), those that stay on top and those that go to the bottom, each in
 * the order it will lie (the card nearest the top first, on the left). A press on a card or its number sends it to the
 * other tray; cards are dragged between the trays and into place; among several of a tray the buttons under a card and
 * Alt with the arrow keys move it by one place. Confirm says what it does and sends both trays as one answer. The
 * server's answer at the deadline keeps every card on top in the order looked at.
 */
export const ScryPrompt: PromptComponent<'Scry'> = ({ options }) => {
  const { answer } = usePrompt()
  const looked = options.cards
  const { asker, objectOf, nameOf } = useNamedCards(options.source, looked)
  const [piles, setPiles] = useState<Piles>(() => startPiles(looked))
  const { root, keep } = useKeptFocus<HTMLDivElement>(piles)
  const [note, setNote] = useState<string | null>(null)
  const dragged = useRef<ObjectId | null>(null)

  const apply = (next: Piles, id: ObjectId, move: string): void => {
    keep(moveButton(id, move))
    setPiles(next)
    const pile = pileOfCard(next, id)
    if (pile === null) return
    const list = next[pile]
    const place = cardPlaceWords(list.indexOf(id), list.length)
    setNote(
      `${nameOf(id)} is ${pile === 'top' ? 'on top' : 'on the bottom'}${place === '' ? '' : `, ${place}`}.`,
    )
  }
  const move = (id: ObjectId, by: -1 | 1): void =>
    apply(shifted(piles, id, by), id, by === -1 ? 'up' : 'down')
  const cross = (id: ObjectId): void => apply(crossed(piles, id), id, 'cross')
  const dropped = (before: ObjectId | null, pile: PileName): void => {
    const id = dragged.current
    dragged.current = null
    if (id !== null) apply(placed(piles, id, pile, before), id, 'cross')
  }
  usePromptKeys(
    Object.fromEntries(looked.slice(0, 10).map((id, place) => [numberKey(place) ?? '', () => cross(id)])),
  )

  const size = traySize(looked.length)
  const total = looked.length
  const tray = (name: PileName) => (
    <Tray
      name={TRAY[name]}
      count={piles[name].length}
      slot={`scry-${name}`}
      size={size}
      hint={TRAY_HINT}
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        event.preventDefault()
        dropped(null, name)
      }}
    >
      <ol
        aria-label={`${TRAY[name]}, the first nearest the top of your library`}
        className="flex flex-wrap content-start gap-2"
      >
        {piles[name].map((id, place) => (
          <TrayCard
            key={id}
            id={id}
            object={objectOf(id)}
            label={nameOf(id)}
            size={size}
            place={place}
            count={piles[name].length}
            caption={placeCaption(place, piles[name].length, name === 'top')}
            act={`Send ${nameOf(id)} to ${name === 'top' ? 'the bottom' : 'the top'}`}
            move="cross"
            hotkey={numberKey(looked.indexOf(id))}
            onPress={cross}
            onShift={move}
            draggable
            onDragStart={(event) => {
              event.dataTransfer.setData('text/plain', String(id))
              event.dataTransfer.effectAllowed = 'move'
              dragged.current = id
            }}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault()
              event.stopPropagation()
              dropped(id, name)
            }}
          />
        ))}
      </ol>
    </Tray>
  )
  const does = confirmTrays(piles.top.length, piles.bottom.length, 'bottom')
  return (
    <PromptLayout
      text={
        <>
          {`${asker}: ${trayQuestion(looked.map(nameOf), 'bottom')}`}
          <span className="sr-only"> {note === null ? scryKeys(total) : note}</span>
        </>
      }
      choices={
        <div
          ref={root}
          data-slot="scry-piles"
          onKeyDown={arrowMoves(move)}
          // What the question, the buttons and the clock leave of a phone's sheet is the trays'.
          className={cn(TRAYS, 'max-h-[max(9rem,calc(var(--sheet-max,40rem)_-_6.5rem))]')}
        >
          {tray('top')}
          {tray('bottom')}
        </div>
      }
    >
      <Button
        className="h-9 px-4"
        aria-label={`Confirm: ${does}`}
        onClick={() => answer({ Scry: { top: [...piles.top], bottom: [...piles.bottom] } })}
      >
        {does}
      </Button>
      {total < 2 ? null : (
        <Button
          variant="outline"
          className="h-9 px-4 disabled:invisible"
          disabled={isStart(piles, looked)}
          onClick={() => {
            setPiles(startPiles(looked))
            setNote(null)
          }}
        >
          Original order
        </Button>
      )}
    </PromptLayout>
  )
}
