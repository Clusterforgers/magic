import { Coins } from 'lucide-react'
import { Fragment, useId, useMemo, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { cn } from '@/lib/utils'
import { usePlay } from '@/features/game/gameContext'
import { useSeatNamer } from '../../names'
import { ManaDot } from '../../ManaPool'
import { askerWords, numberKey, numberKeysWords, optionLabel, optionSentence } from '../choiceText'
import { BarredLine } from '../BarredLine'
import { withBarred } from '../barredText'
import { KeyHint } from '../KeyHint'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { ObjectId } from '@/protocol/generated'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useChoiceTargets } from '../useChoiceTargets'
import { choicesWithTargets } from '../choiceTargets'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'
import { useDecisionHome } from '../useDecisionHome'
import { ownFirst } from '../ownFirst'
import { EachCard } from './EachCard'
import { ManaMix } from './ManaMix'
import { inlineOptions } from '../home'
import { SymbolText } from '../../SymbolText'

/** More options than this get a filter field: a card name is chosen among all the cards of the game. */
const FILTER_FROM = 12

/**
 * One of a short list (a color, a player, a name). Each option is a big button that answers at once,
 * numbered 1 to 9 and 0 for the keyboard, and focus starts on the first, the option the response clock takes. A color
 * carries its mana symbol and the viewer's own seat says so. The list scrolls inside the strip when it is long, and a
 * list of more than 12 options (a card name, a creature type) has a filter field above it that narrows the buttons by
 * their words, and starts with the types of the viewer's own cards. A
 * way or face that cannot be used now stands at its place with why (`BarredLine`). A
 * choice made while a spell or ability is announced (the face or the way to cast it) has Undo, and Escape, to back out.
 */
const OneOption: PromptComponent<'ChooseOption'> = ({ options }) => {
  const { answer, asking } = usePrompt()
  const { home } = useDecisionHome()
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const votedIds = useMemo(
    () => options.options.flatMap((option) => ('SecretObject' in option ? [option.SecretObject] : [])),
    [options.options],
  )
  const voted = useObjects(votedIds)
  const objectName = (id: ObjectId): string =>
    voted.find((object) => object?.id === id)?.name ?? 'a permanent'
  const first = useRef<HTMLButtonElement>(null)
  useDefaultFocus(first)
  const idBase = useId()

  const [filter, setFilter] = useState('')
  const filtering = options.options.length > FILTER_FROM
  const needle = filter.trim().toLowerCase()
  const objects = usePlay((state) => state.objectsById)
  // The places of the types of the viewer's own cards in a long list, as they were when it was asked.
  const [own] = useState(() =>
    filtering
      ? ownFirst(
          options.options.map((option) => optionLabel(option, seatName, me)),
          Object.values(objects),
          me,
          options.source,
        )
      : [],
  )
  // A word of the card's own ("Khans") says what it gives.
  const gives = (index: number, word: string): string => {
    const does = asking?.gives?.[index]
    return does === undefined || does === '' ? word : `${word}: ${does}`
  }
  // An option keeps its index in the whole list, so the answer is the same wherever it stands and whatever is hidden.
  const all = options.options.map((option, index) => ({
    option,
    index,
    label: gives(index, optionLabel(option, seatName, me, objectName)),
  }))
  const choices = [
    ...own.flatMap((place) => all[place] ?? []),
    ...all.filter(({ index }) => !own.includes(index)),
  ].filter((choice) => !filtering || choice.label.toLowerCase().includes(needle))
  // What the card has and cannot be chosen now stands at its place among the others, with why, and takes no key.
  const barred = filtering ? [] : (options.barred ?? [])
  const lines = withBarred(
    choices.map((choice, place) => ({ ...choice, place })),
    barred,
  )
  const aimed = useChoiceTargets(
    (choice) =>
      typeof choice === 'object' && 'ChooseOption' in choice ? (all[choice.ChooseOption]?.label ?? '') : '',
    'the way',
  )
  const choose = (index: number) => () => aimed.choose({ ChooseOption: index })
  usePromptKeys(
    Object.fromEntries(
      choices.slice(0, 10).map((choice, place) => [numberKey(place) ?? '', choose(choice.index)]),
    ),
  )

  const sentence = optionSentence(askerWords(source?.name), asking?.question ?? options.text ?? '')
  return (
    <PromptLayout
      through={aimed.marks !== null}
      text={
        <>
          {[sentence, aimed.said].filter(Boolean).join(' ')}
          {aimed.marks}
          <span className="sr-only"> {numberKeysWords(choices.length)}</span>
        </>
      }
      inline={!filtering && lines.length <= inlineOptions(home)}
      choices={
        <>
          {filtering ? (
            <Input
              type="search"
              aria-label="Filter options"
              placeholder="Filter by name"
              autoComplete="off"
              value={filter}
              className="h-9 min-w-40 flex-1 basis-40"
              onChange={(event) => setFilter(event.target.value)}
            />
          ) : null}
          <div
            role="group"
            aria-label="Options"
            aria-describedby={barred.map((entry) => `${idBase}-${entry.at}`).join(' ') || undefined}
            data-slot="option-list"
            className={cn(
              'flex basis-full flex-wrap items-center gap-2 overflow-y-auto p-0.5',
              filtering ? 'max-h-44' : 'max-h-72',
            )}
          >
            {lines.map((line) => {
              if ('why' in line)
                return (
                  <BarredLine
                    key={`barred-${line.at}`}
                    id={`${idBase}-${line.at}`}
                    label={optionLabel(line.option, seatName, me, objectName)}
                    why={line.why}
                    short={line.short}
                  />
                )
              const { option, index, label, place } = line
              const key = numberKey(place)
              return (
                <Fragment key={index}>
                  {/* The types of the own cards stand apart from the whole list. */}
                  {place > 0 && own.includes(choices[place - 1]?.index ?? -1) && !own.includes(index) ? (
                    <div data-slot="own-options-end" className="h-px basis-full bg-border" />
                  ) : null}
                  <Button
                    ref={place === 0 ? first : undefined}
                    variant="outline"
                    // A sentence takes the lines it needs: cut at the edge, two options could read the same.
                    className="h-auto min-h-10 max-w-full justify-start px-4 py-1.5 text-left leading-snug whitespace-normal"
                    aria-label={label}
                    aria-keyshortcuts={key}
                    disabled={!aimed.fits({ ChooseOption: index })}
                    onClick={choose(index)}
                  >
                    {'Color' in option ? <ManaDot type={option.Color} /> : null}
                    {'Side' in option ? <Coins aria-hidden="true" /> : null}
                    <span className="min-w-0">
                      <SymbolText text={label} />
                    </span>
                    {key === undefined ? null : <KeyHint>{key}</KeyHint>}
                  </Button>
                </Fragment>
              )
            })}
          </div>
        </>
      }
    >
      {options.can_cancel === true ? (
        <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
      ) : null}
    </PromptLayout>
  )
}

/** ChooseOption: one of a list, or, asked as one, the colours of several mana (`ManaMix`) or a choice about each of several cards (`EachCard`). */
export const ChooseOptionPrompt: PromptComponent<'ChooseOption'> = ({ options }) => {
  const { asking } = usePrompt()
  // The targets of a way or a face are asked with it, not as several answers of the same kind.
  const asOne = choicesWithTargets(asking).length > 0 ? undefined : asking?.as_one
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  if (asOne === undefined) return <OneOption options={options} />
  if ((asOne.cards?.length ?? 0) === 0) return <ManaMix options={options} asOne={asOne} />
  return (
    <EachCard
      source={options.source}
      text={options.text ?? ''}
      asOne={asOne}
      labels={options.options.map((option) => optionLabel(option, seatName, me))}
    />
  )
}
