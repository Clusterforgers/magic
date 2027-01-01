import { useEffect, useId, useMemo, useRef, useState } from 'react'
import type { FormEvent, ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { costPips, costText } from '../../cardModel'
import { SIZE } from '../../cardSize'
import { ManaPips } from '../../ManaPips'
import { askerWords } from '../choiceText'
import {
  firstAllowed,
  isAllowed,
  numberProblem,
  numberSentence,
  numberWords,
  rangeWords,
  saysRange,
  step,
  topOf,
  totalFor,
  xLeftAt,
  xLeftWords,
} from '../numberChoice'
import { NUMBER_BUTTONS } from '../home'
import { usePrompt } from '../PromptContext'
import type { NumberOptions } from '@/protocol/generated'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useDecisionHome } from '../useDecisionHome'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'

/**
 * ChooseNumber: a number from `min` to `max` (X, or how many times to pay a cost). A field takes a typed number (the
 * arrow keys step it, Enter confirms), the minus and plus buttons and the slider step over numbers `except` names,
 * and focus starts in the field on the smallest allowed number, the answer the response clock gives. For an X of a
 * mana cost the total cost for the chosen X is shown. Confirm is off, with the reason, for a number not allowed;
 * Undo or Escape, even from the field, backs out of the cast when the options allow it. The first numbers of
 * an announcement are buttons instead that answer on a press (`NumberButtons`).
 */
export const ChooseNumberPrompt: PromptComponent<'ChooseNumber'> = ({ options }) => {
  // What the field begins with once the player left the buttons for it: a digit typed, or the first number they lack.
  const [typed, setTyped] = useState<string | null>(null)
  const first = firstNumbers(options)
  if (first === null || typed !== null) return <NumberField options={options} start={typed ?? undefined} />
  return <NumberButtons options={options} {...first} onMore={setTyped} />
}

/**
 * The numbers of an announcement that get a button each, and the first one beyond them when there are more; null for any
 * other choice of a number.
 */
function firstNumbers(options: NumberOptions): { numbers: readonly number[]; beyond?: number } | null {
  if (options.can_cancel !== true) return null
  const { min, max } = options
  const all = max !== null && max - min + 1 <= NUMBER_BUTTONS
  // One place of the row is the way to the numbers beyond it.
  const span = all ? max - min + 1 : NUMBER_BUTTONS - 1
  const numbers = Array.from({ length: span }, (_, at) => min + at).filter((n) => isAllowed(options, n))
  return all ? { numbers } : { numbers, beyond: min + span }
}

/**
 * The numbers of an announcement as a row of buttons: a press answers, since the chip of the step takes it back. Each
 * says the total cost for it, and what a number of extra costs leaves for the X still to come; the digit keys press the
 * first ten. The one number left (an X held at 0) is a button that goes on with it. Where there are numbers `beyond`
 * the row, its last button opens the field for them, and so does a digit, which may be the first of several.
 */
function NumberButtons({
  options,
  numbers,
  beyond,
  onMore,
}: {
  options: NumberOptions
  numbers: readonly number[]
  beyond?: number
  onMore: (typed: string) => void
}) {
  const { answer, asking } = usePrompt()
  const { home } = useDecisionHome()
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const first = useRef<HTMLButtonElement>(null)
  useDefaultFocus(first)
  const text = asking?.question ?? options.text ?? ''
  const choose = (value: number) => () => void answer({ ChooseNumber: { Number: value } })
  const byDigit =
    beyond === undefined
      ? numbers.filter((n) => n < 10).map((n) => [String(n), choose(n)] as const)
      : Array.from({ length: 10 }, (_, n) => [String(n), () => onMore(String(n))] as const)
  usePromptKeys(Object.fromEntries(byDigit))
  const costOf = (n: number): string | undefined =>
    options.cost === undefined ? undefined : costText(totalFor(options.cost, options.per_x ?? 0, n))
  return (
    <PromptLayout
      text={numberSentence(askerWords(source?.name), text)}
      // A phone's bar has no row for them under its question: they stand in its window.
      inline={home !== 'bar'}
      choices={
        <div
          role="group"
          aria-label={text === '' ? 'Number' : text}
          data-slot="number-buttons"
          className="number-buttons"
        >
          {numbers.map((n, place) => {
            const cost = costOf(n)
            const left = xLeftWords(xLeftAt(options, n))
            const words =
              numbers.length === 1 ? `Go on with ${numberWords(options.text ?? '', n)}` : numberWords(text, n)
            return (
              <Button
                key={n}
                ref={place === 0 ? first : undefined}
                variant="outline"
                className="h-10 min-w-10 flex-col gap-0 px-2 leading-tight tabular-nums pointer-coarse:h-11 pointer-coarse:min-w-11"
                aria-label={
                  left !== undefined
                    ? `${words}, ${left}`
                    : numbers.length === 1
                      ? words
                      : cost === undefined
                        ? String(n)
                        : `${n}, total cost ${cost}`
                }
                title={cost === undefined ? undefined : `Total cost ${cost}`}
                aria-keyshortcuts={n < 10 && beyond === undefined ? String(n) : undefined}
                onClick={choose(n)}
              >
                {numbers.length === 1 ? words : n}
                {left === undefined ? null : (
                  <span data-slot="x-left" className="text-muted-foreground text-xs font-normal">
                    {left}
                  </span>
                )}
              </Button>
            )
          })}
          {beyond === undefined ? null : (
            <Button
              variant="outline"
              className="h-10 min-w-10 px-2 tabular-nums pointer-coarse:h-11 pointer-coarse:min-w-11"
              aria-label={`${beyond} or more`}
              title={`${beyond} or more`}
              onClick={() => onMore(String(beyond))}
            >
              {beyond}+
            </Button>
          )}
        </div>
      }
    >
      <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
    </PromptLayout>
  )
}

/** Props of `NumberField`. */
export interface NumberFieldProps {
  options: NumberOptions
  /** What stands in the field at first; the smallest allowed number without it. */
  start?: string
  /** The question, when it is not the one the decision asks. */
  question?: string
  /** What Confirm says for a number; `numberWords` without it. */
  words?: (n: number) => string
  /** Sends the number, when it is a part of the answer. */
  onNumber?: (n: number) => void
  /** The answer beside Confirm that gives no number. */
  decline?: ReactNode
}

/** A number typed or stepped to, sent with Confirm: a wide range, or a number that cannot be taken back. */
export function NumberField({ options, start, question, words, onNumber, decline }: NumberFieldProps) {
  const { answer, asking } = usePrompt()
  const { home } = useDecisionHome()
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const [typed, setTyped] = useState(() => (start === undefined ? String(firstAllowed(options)) : ''))
  const field = useRef<HTMLInputElement>(null)
  useDefaultFocus(field)
  // Set after the focus, so that the cursor stands behind it and the next digit follows.
  useEffect(() => {
    if (start !== undefined) setTyped(start)
  }, [start])
  const fieldId = useId()
  const problemId = useId()
  const formId = useId()

  const value = typed.trim() === '' ? Number.NaN : Number(typed)
  const problem = numberProblem(options, value)
  const top = topOf(options)
  const current = Number.isFinite(value) ? value : options.min
  const set = (n: number): void => setTyped(String(n))
  const text = question ?? asking?.question ?? options.text ?? ''
  const label = text === '' ? 'Number' : text
  const total =
    options.cost === undefined || problem !== undefined
      ? undefined
      : totalFor(options.cost, options.per_x ?? 0, value)
  const left = problem === undefined ? xLeftWords(xLeftAt(options, value)) : undefined

  const confirm = (event?: FormEvent): void => {
    event?.preventDefault()
    if (problem !== undefined) return
    if (onNumber === undefined) answer({ ChooseNumber: { Number: value } })
    else onNumber(value)
  }
  const sentence = numberSentence(askerWords(source?.name), text)

  return (
    <PromptLayout
      text={
        <>
          {sentence}
          {/* Words that give the range already are not read twice. */}
          {saysRange(options, text) ? null : <span className="sr-only"> {rangeWords(options)}</span>}
        </>
      }
      // A phone's bar has no row for them under its question: they stand in its window.
      inline={home !== 'bar'}
      choices={
        <form
          id={formId}
          className="flex flex-wrap items-center gap-2 sm:flex-nowrap"
          data-slot="number-form"
          onSubmit={confirm}
        >
          {/* Enter in a field submits through it; the visible answer stands at the band's right end. */}
          <button type="submit" hidden tabIndex={-1} />
          <label htmlFor={fieldId} className="sr-only">
            {label}
          </label>
          <Button
            type="button"
            variant="outline"
            className="h-10 w-10"
            aria-label="Less"
            disabled={step(options, current, -1) === current}
            onClick={() => set(step(options, current, -1))}
          >
            −
          </Button>
          <Input
            ref={field}
            id={fieldId}
            type="number"
            inputMode="numeric"
            className="h-10 w-20 text-center tabular-nums"
            min={options.min}
            max={top}
            value={typed}
            aria-invalid={problem !== undefined}
            aria-describedby={problem === undefined ? undefined : problemId}
            onChange={(event) => setTyped(event.target.value)}
            onKeyDown={(event) => {
              // The arrows skip the numbers that are not allowed, as the buttons do.
              if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
              event.preventDefault()
              set(step(options, current, event.key === 'ArrowUp' ? 1 : -1))
            }}
          />
          <Button
            type="button"
            variant="outline"
            className="h-10 w-10"
            aria-label="More"
            disabled={step(options, current, 1) === current}
            onClick={() => set(step(options, current, 1))}
          >
            +
          </Button>
          {options.max === null ? null : (
            <input
              type="range"
              aria-label={`${label} (slider)`}
              // The stepper says the same; the slider joins it where the band is wide.
              className="hidden w-40 accent-current @min-[100rem]/band:block"
              min={options.min}
              max={top}
              step={1}
              value={Math.min(Math.max(current, options.min), top)}
              onChange={(event) => {
                const wanted = Number(event.target.value)
                set(isAllowed(options, wanted) ? wanted : step(options, wanted, 1))
              }}
            />
          )}
          {total === undefined ? null : (
            <span data-slot="number-total" className="flex items-center gap-1.5 text-sm">
              Total cost
              <ManaPips pips={costPips(total)} sizeClass={SIZE.compact.pip} label="Total cost" />
            </span>
          )}
          {left === undefined ? null : (
            <span data-slot="x-left" className="text-sm">
              {left}
            </span>
          )}
          {problem === undefined ? null : (
            <p id={problemId} data-slot="number-problem" className="text-muted-foreground basis-full text-sm">
              {problem}
            </p>
          )}
        </form>
      }
    >
      <Button
        type="submit"
        form={formId}
        className="h-10 px-4"
        data-slot="number-confirm"
        disabled={problem !== undefined}
      >
        {problem === undefined ? (words?.(value) ?? numberWords(text, value)) : 'Choose'}
      </Button>
      {decline}
      {options.can_cancel === true ? (
        <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
      ) : null}
    </PromptLayout>
  )
}
