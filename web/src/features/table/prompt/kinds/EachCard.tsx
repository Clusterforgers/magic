import { useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { AsOne, AutoYield, ObjectId } from '@/protocol/generated'
import { useSeatNamer } from '../../names'
import { CHOSEN_BUTTON } from '../../ChosenMark'
import { aboutEach, eachAnswer, eachConfirm, eachFits, eachSentence, nextChoice } from '../asOne'
import type { Each } from '../asOne'
import { askerWords } from '../choiceText'
import { uniqueNames } from '../combatText'
import { markCards, useCardMarks } from '../marks'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { TargetFace } from '../TargetFace'
import { useObjects } from '../useCombatNames'
import { AlwaysAnswer } from './AlwaysAnswer'

/** Props of `EachCard`. */
export interface EachCardProps {
  source: ObjectId
  /** The question about the first card, in the engine's words. */
  text: string
  asOne: AsOne
  /** The answers there are, the first the one the response clock gives; `null` for a yes or no. */
  labels: readonly string[] | null
  /** The seat's own ability that asks a yes or no, which it may answer for the rest of the game. */
  ability?: AutoYield | null
}

const YES_NO = ['No', 'Yes'] as const

/**
 * The same question about each of several cards, asked once (`docs/ui-design.md`, Flows of several steps, rule 7): a row
 * for each card with its picture and its answers side by side, buttons that give every card one answer where that can be
 * paid for, and one Confirm that says how many of each. A press on a card of the table or the hand moves its answer on.
 */
export function EachCard({ source, text, asOne, labels, ability = null }: EachCardProps) {
  const { answer } = usePrompt()
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  const cards = useMemo(() => asOne.cards ?? [], [asOne])
  const known = useObjects(useMemo(() => [source, ...cards], [source, cards]))
  const names = useMemo(
    () => uniqueNames(cards.map((id, at) => ({ id, name: known[at + 1]?.name ?? 'A card' }))),
    [cards, known],
  )
  const answers = labels ?? YES_NO
  const [each, setEach] = useState<Each>(() => cards.map(() => 0))
  const most = labels === null ? asOne.most_yes : undefined
  const set = (at: number, choice: number): void => {
    const next = each.map((old, place) => (place === at ? choice : old))
    if (labels !== null || eachFits(next, asOne)) setEach(next)
  }
  // What the yes of one more card would cost cannot be paid: its Yes waits until another is taken back.
  const full = most !== undefined && each.filter((choice) => choice === 1).length >= most

  const chosen = useMemo(() => cards.filter((_, at) => each[at] !== 0), [cards, each])
  const marks = useMemo(() => markCards([], cards, chosen), [cards, chosen])
  useCardMarks(
    marks,
    (id) => {
      const at = cards.indexOf(id)
      if (at >= 0)
        setEach(nextChoice(each, at, answers.length, labels === null ? asOne : { times: asOne.times }))
    },
    { toggles: true },
  )

  const whole = answers.flatMap((label, choice) =>
    each.every((now) => now === choice) || (choice === 1 && most !== undefined) ? [] : [{ label, choice }],
  )
  const owner = (at: number): string => {
    const controller = known[at + 1]?.controller
    return controller === undefined || controller === me ? '' : ` (${seatName(controller)})`
  }
  return (
    <PromptLayout
      text={
        <>
          {eachSentence(askerWords(known[0]?.name), aboutEach(text, known[1]?.name), cards)}
          {most === undefined ? null : ` You can pay for ${most}.`}
        </>
      }
      choices={
        <>
          <ul
            aria-label="Your answer for each card"
            data-slot="each-card"
            className="grid basis-full grid-cols-[repeat(auto-fill,minmax(min(100%,18rem),1fr))] gap-1.5"
          >
            {cards.map((id, at) => {
              const label = `${names.get(id) ?? 'A card'}${owner(at)}`
              return (
                <li
                  key={id}
                  data-slot="each-row"
                  className="flex items-center gap-3 rounded-md border bg-background px-2 py-1.5"
                >
                  <TargetFace id={id} />
                  <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
                    <span className="min-w-28 flex-1 text-sm font-medium break-words">{label}</span>
                    <div role="group" aria-label={label} className="flex flex-wrap gap-1.5">
                      {answers.map((words, choice) => {
                        const on = each[at] === choice
                        return (
                          <Button
                            key={choice}
                            variant="outline"
                            className={cn(
                              'h-10 px-3 aria-disabled:opacity-50 pointer-coarse:h-11',
                              on && CHOSEN_BUTTON,
                            )}
                            aria-pressed={on}
                            aria-disabled={(!on && choice === 1 && full) || undefined}
                            onClick={() => set(at, choice)}
                          >
                            {words}
                          </Button>
                        )
                      })}
                    </div>
                  </div>
                </li>
              )
            })}
          </ul>
          <div
            role="group"
            aria-label="The same for every card"
            className="flex min-h-8 flex-wrap gap-1.5 pointer-coarse:min-h-11"
          >
            {whole.map(({ label, choice }) => (
              <Button
                key={choice}
                size="sm"
                variant="outline"
                onClick={() => setEach(cards.map(() => choice))}
              >
                {`${label} for all`}
              </Button>
            ))}
          </div>
          {ability === null ? null : (
            <AlwaysAnswer
              ability={ability}
              noYes={most !== undefined}
              onAlways={(yes) =>
                void answer(
                  eachAnswer(
                    cards.map(() => (yes ? 1 : 0)),
                    true,
                  ),
                )
              }
            />
          )}
        </>
      }
    >
      <Button
        className="h-10 px-4"
        data-slot="each-confirm"
        onClick={() => void answer(eachAnswer(each, labels === null))}
      >
        {eachConfirm(each, answers)}
      </Button>
    </PromptLayout>
  )
}
