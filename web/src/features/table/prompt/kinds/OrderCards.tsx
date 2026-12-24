import { useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import type { ObjectId } from '@/protocol/generated'
import { ORDER_KEYS, orderTitle } from '../cardsText'
import { CardTrays } from '../CardTrays'
import { askerWords, numberKey } from '../choiceText'
import { uniqueNames } from '../combatText'
import { orderPreview, pileOf } from '../lookText'
import { moved } from '../orderText'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { useObjects } from '../useCombatNames'
import { usePromptKeys } from '../usePromptKeys'

const NONE: readonly ObjectId[] = []

/**
 * OrderCards: cards put on top or on the bottom of a library in an order. They stand in two trays (`CardTrays`): a press
 * on a card gives it the next place, a press on a placed one takes it back, and whatever is left follows as it lies, so
 * the one card that matters is one press. Confirm stands open from the start and sends every card, the one nearest the
 * top of the library first. The server's answer at the deadline is the order offered.
 */
export const OrderCardsPrompt: PromptComponent<'OrderCards'> = ({ options }) => {
  const { answer } = usePrompt()
  const cards = options.cards
  const known = useObjects(useMemo(() => [options.source, ...cards], [options.source, cards]))
  const labels = useMemo(
    () => uniqueNames(cards.map((id, place) => ({ id, name: known[place + 1]?.name ?? 'A card' }))),
    [cards, known],
  )
  const [picked, setPicked] = useState<readonly ObjectId[]>(NONE)
  const rest = cards.filter((id) => !picked.includes(id))
  const order = [...picked, ...rest]
  const nameOf = (id: ObjectId): string => labels.get(id) ?? 'A card'
  const press = (id: ObjectId): void =>
    setPicked((now) => (now.includes(id) ? now.filter((other) => other !== id) : [...now, id]))
  const place = (id: ObjectId, tray: 'placed' | 'rest', before: ObjectId | null): void =>
    setPicked((now) => {
      if (id === before) return now
      const others = now.filter((other) => other !== id)
      if (tray === 'rest') return others
      const at = before === null ? -1 : others.indexOf(before)
      return others.toSpliced(at < 0 ? others.length : at, 0, id)
    })
  const keyOf = (id: ObjectId): string | undefined => numberKey(cards.indexOf(id))
  usePromptKeys(Object.fromEntries(cards.slice(0, 10).map((id) => [keyOf(id) ?? '', () => press(id)])))

  const words = options.text ?? ''
  const pile = pileOf(words)
  const confirm =
    picked.length === 0 ? 'Keep this order' : pile === 'top' ? 'Put them on top' : 'Put them on the bottom'
  return (
    <PromptLayout
      cards
      text={
        <>
          {`${askerWords(known[0]?.name)}: ${words === '' ? orderTitle(cards.length) : words}`}
          <span className="sr-only">
            {' '}
            {picked.length === 0 ? '' : `${orderPreview(order.map(nameOf), pile)} `}
            {ORDER_KEYS}
          </span>
        </>
      }
      choices={
        <CardTrays<'placed' | 'rest'>
          slot="order"
          trays={[
            {
              key: 'placed',
              name: pile === 'top' ? 'First on top' : 'First is highest',
              ids: picked,
              empty:
                pile === 'top' ? 'Press the card you want to draw first' : 'Press the card that lies highest',
              ordered: true,
            },
            {
              key: 'rest',
              name: picked.length === 0 ? 'In this order now' : 'Then these, as they lie',
              ids: rest,
              empty: 'Every card has its place',
              away: true,
            },
          ]}
          nameOf={nameOf}
          labelOf={(id, tray) =>
            tray === 'placed'
              ? `${nameOf(id)}, place ${picked.indexOf(id) + 1}. Press to take it back.`
              : `${nameOf(id)}, not placed`
          }
          hotkeyOf={keyOf}
          onPress={press}
          onMove={(id, by) => {
            const at = picked.indexOf(id)
            if (at >= 0) setPicked(moved(picked, at, by))
          }}
          onDrop={place}
        />
      }
    >
      <Button
        className="h-10 px-4"
        aria-label={`Confirm: ${confirm}`}
        onClick={() => answer({ OrderCards: order })}
      >
        {confirm}
      </Button>
      {picked.length === 0 ? null : (
        <Button variant="ghost" className="h-10 px-4" onClick={() => setPicked(NONE)}>
          Start over
        </Button>
      )}
    </PromptLayout>
  )
}
