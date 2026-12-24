import { useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import type { CardsOptions, ObjectId } from '@/protocol/generated'
import { distinctCards } from '../cardsText'
import { CardTrays } from '../CardTrays'
import { askerWords, numberKey } from '../choiceText'
import { uniqueNames } from '../combatText'
import { lookKeys, lookProgress, splitLooked, splitTitle } from '../lookText'
import type { Split } from '../lookText'
import { OneLooked } from '../OneLooked'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { useObjects } from '../useCombatNames'
import { usePromptKeys } from '../usePromptKeys'

/**
 * A question that splits cards in two (`splitOf`): a surveil, the cards of a scry that go to the bottom, two piles. The
 * cards stand in two trays that say where they go; a press or the card's number sends a card to the other one, each tray
 * in the order looked at. Confirm says what it does and answers with the cards that go, the `ChooseCards` answer the
 * engine expects. The server's answer at the deadline is none of them. One card looked at has its two answers as
 * buttons (`OneLooked`).
 */
export function ScryCards({ options, split }: { options: CardsOptions; split: Split }) {
  const { answer } = usePrompt()
  const looked = useMemo(() => distinctCards(options.from), [options.from])
  const known = useObjects(useMemo(() => [options.source, ...looked], [options.source, looked]))
  const labels = useMemo(
    () => uniqueNames(looked.map((id, place) => ({ id, name: known[place + 1]?.name ?? 'A card' }))),
    [looked, known],
  )
  const [away, setAway] = useState<ReadonlySet<ObjectId>>(() => new Set())
  const press = (id: ObjectId): void =>
    setAway((now) => {
      const next = new Set(now)
      if (!next.delete(id)) next.add(id)
      return next
    })
  const [only] = looked
  const alone = looked.length === 1 && split.alone !== undefined
  const keyOf = (id: ObjectId): string | undefined => numberKey(looked.indexOf(id))
  usePromptKeys(
    alone ? {} : Object.fromEntries(looked.slice(0, 10).map((id) => [keyOf(id) ?? '', () => press(id)])),
  )

  const nameOf = (id: ObjectId): string => labels.get(id) ?? 'A card'
  const asker = askerWords(known[0]?.name)
  const words = options.text ?? ''
  const question = `${asker}: ${words === '' ? splitTitle(split, looked.length) : words}`
  if (alone && only !== undefined && split.alone !== undefined) {
    return (
      <OneLooked
        id={only}
        asker={asker}
        away={split.alone}
        onAnswer={(goes) => answer({ ChooseCards: goes ? [only] : [] })}
      />
    )
  }
  const { top, away: going } = splitLooked(looked, away)
  const confirm = split.confirm(going.length, looked.length)
  const stays = {
    key: 'top' as const,
    name: split.stay,
    ids: top,
    empty: 'Press a card to put it here',
  }
  const goes = {
    key: 'away' as const,
    name: split.go,
    ids: going,
    empty: 'Press a card to send it here',
    away: true,
  }
  return (
    <PromptLayout
      cards
      text={
        <>
          {question}
          <span className="sr-only">
            {' '}
            {away.size > 0 ? `${lookProgress(top.length, going.length, split)} ` : ''}
            {lookKeys(looked.length)}
          </span>
        </>
      }
      choices={
        <CardTrays<'top' | 'away'>
          slot="look"
          trays={split.goFirst ? [goes, stays] : [stays, goes]}
          nameOf={nameOf}
          labelOf={(id, tray) =>
            `${nameOf(id)}, ${(tray === 'away' ? split.go : split.stay).toLowerCase()}, card ${looked.indexOf(id) + 1} of ${looked.length}`
          }
          hotkeyOf={keyOf}
          onPress={press}
        />
      }
    >
      <Button
        className="h-10 px-4"
        aria-label={`Confirm: ${confirm}`}
        onClick={() => answer({ ChooseCards: going })}
      >
        {confirm}
      </Button>
    </PromptLayout>
  )
}
