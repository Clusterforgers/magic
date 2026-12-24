import { useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import type { ObjectId } from '@/protocol/generated'
import { cardPlaceWords } from '../cardsText'
import { CardTrays } from '../CardTrays'
import { askerWords, numberKey } from '../choiceText'
import { uniqueNames } from '../combatText'
import { TOP_PILE } from '../lookText'
import { OneLooked } from '../OneLooked'
import { crossed, isStart, pileOfCard, placed, scryKeys, shifted, startPiles } from '../scryPiles'
import type { PileName, Piles } from '../scryPiles'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { splitWords } from '../trays'
import type { PromptComponent } from '../types'
import { useObjects } from '../useCombatNames'
import { usePromptKeys } from '../usePromptKeys'

const SCRY_WORDS = 'Scry: choose which cards go to the bottom and put the piles in order.'

/**
 * Scry: the cards looked at in two trays (`CardTrays`), the ones that stay on top and the ones for the bottom, each in
 * the order it will lie, the card nearest the top first. A press, or the number of the card in the order looked at,
 * sends a card to the other tray, last there. Confirm says how many go to the bottom and sends both trays as one
 * answer; the server's answer at the deadline keeps every card on top in the order looked at. One card has its two
 * answers as buttons (`OneLooked`).
 */
export const ScryPrompt: PromptComponent<'Scry'> = ({ options }) => {
  const { answer } = usePrompt()
  const looked = options.cards
  const known = useObjects(useMemo(() => [options.source, ...looked], [options.source, looked]))
  const labels = useMemo(
    () => uniqueNames(looked.map((id, place) => ({ id, name: known[place + 1]?.name ?? 'A card' }))),
    [looked, known],
  )
  const [piles, setPiles] = useState<Piles>(() => startPiles(looked))
  const [note, setNote] = useState('')
  const nameOf = (id: ObjectId): string => labels.get(id) ?? 'A card'

  const apply = (next: Piles, id: ObjectId): void => {
    setPiles(next)
    const pile = pileOfCard(next, id)
    if (pile === null) return
    const list = next[pile]
    setNote(
      `${nameOf(id)} is ${pile === 'top' ? 'on top' : 'on the bottom'}, ${cardPlaceWords(list.indexOf(id), list.length)}.`,
    )
  }
  const cross = (id: ObjectId): void => apply(crossed(piles, id), id)
  const keyOf = (id: ObjectId): string | undefined => numberKey(looked.indexOf(id))
  const [only] = looked
  usePromptKeys(
    looked.length === 1
      ? {}
      : Object.fromEntries(looked.slice(0, 10).map((id) => [keyOf(id) ?? '', () => cross(id)])),
  )

  const asker = askerWords(known[0]?.name)
  const question = `${asker}: ${options.text === undefined || options.text === '' ? SCRY_WORDS : options.text}`
  if (looked.length === 1 && only !== undefined) {
    return (
      <OneLooked
        id={only}
        asker={asker}
        away="to the bottom"
        onAnswer={(goes) =>
          answer({ Scry: goes ? { top: [], bottom: [only] } : { top: [only], bottom: [] } })
        }
      />
    )
  }
  const words = splitWords(piles.bottom.length, looked.length, 'on the bottom')
  return (
    <PromptLayout
      cards
      text={
        <>
          {question}
          <span className="sr-only">
            {' '}
            {note} {scryKeys(looked.length)}
          </span>
        </>
      }
      choices={
        <CardTrays<PileName>
          slot="scry"
          trays={[
            {
              key: 'top',
              name: TOP_PILE,
              ids: piles.top,
              empty: 'Press a card to keep it on top',
              ordered: true,
            },
            {
              key: 'bottom',
              name: 'On the bottom',
              ids: piles.bottom,
              empty: 'Press a card to send it here',
              ordered: true,
              away: true,
            },
          ]}
          nameOf={nameOf}
          labelOf={(id, tray) => `Send ${nameOf(id)} to the ${tray === 'top' ? 'bottom' : 'top'}`}
          hotkeyOf={keyOf}
          onPress={cross}
          onMove={(id, by) => apply(shifted(piles, id, by), id)}
          onDrop={(id, tray, before) => apply(placed(piles, id, tray, before), id)}
        />
      }
    >
      <Button
        className="h-10 px-4"
        aria-label={`Confirm: ${words}`}
        onClick={() => answer({ Scry: { top: [...piles.top], bottom: [...piles.bottom] } })}
      >
        {words}
      </Button>
      {isStart(piles, looked) ? null : (
        <Button
          variant="ghost"
          className="h-10 px-4"
          onClick={() => {
            setPiles(startPiles(looked))
            setNote('')
          }}
        >
          Original order
        </Button>
      )}
    </PromptLayout>
  )
}
