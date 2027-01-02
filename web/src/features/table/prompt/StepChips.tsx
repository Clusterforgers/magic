import { useEffect, useMemo, useRef } from 'react'
import type { ReactNode } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId, AnnouncedStep } from '@/protocol/generated'
import { useSeatNamer } from '../names'
import { SymbolText } from '../SymbolText'
import { usePrompt } from './PromptContext'
import { OTHER_MODE, payingWords, saidAgain, stepWords } from './stepText'
import { optionObject } from './choiceText'
import { isTyping } from './usePromptKeys'

const NO_STEPS: readonly AnnouncedStep[] = []

/** The objects a step names. */
function named({ chose }: AnnouncedStep): ObjectId[] {
  if ('Cards' in chose) return chose.Cards.cards
  if ('Pile' in chose) return chose.Pile.cards
  if ('Targets' in chose) return chose.Targets.flatMap((one) => ('Object' in one ? [one.Object.id] : []))
  if ('Shares' in chose) return chose.Shares.flatMap(([one]) => ('Object' in one ? [one.Object.id] : []))
  return 'Option' in chose ? [optionObject(chose.Option) ?? []].flat() : []
}

/**
 * What the player chose so far in the spell or ability being announced, one chip each in the order chosen, over the
 * next question. A press on a chip asks that step again and keeps the ones before it; Backspace goes back one step.
 * A step with no way back (something hidden was seen after it) stays in sight and takes no press. Nothing before the
 * first answer and for a question no announcement asks. A mode whose words are the question `asked` stands as the way back
 * alone, or not at all where there is none. `children` stand after the last chip.
 */
export function StepChips({ asked = '', children }: { asked?: string; children?: ReactNode }) {
  const { asking, answer, paying } = usePrompt()
  const steps = asking?.steps ?? NO_STEPS
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  const ids = useMemo(() => steps.flatMap(named), [steps])
  const names = usePlay(useShallow((state) => ids.map((id) => state.objectsById[id]?.name)))
  const row = useRef<HTMLOListElement>(null)
  // The last step stays in view where the row is wider than its home.
  useEffect(() => {
    row.current?.lastElementChild?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
  }, [steps])
  const last = steps.at(-1)?.back
  useEffect(() => {
    if (last === undefined) return undefined
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== 'Backspace' || event.repeat || event.defaultPrevented || isTyping(event.target))
        return
      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
      event.preventDefault()
      answer({ Back: last })
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [last, answer])
  if (steps.length === 0) return null
  const object = (id: ObjectId): string => names[ids.indexOf(id)] ?? 'a card'
  return (
    <ol ref={row} data-slot="prompt-steps" aria-label="Chosen so far" className="step-chips">
      {steps.map(({ back, chose }, index) => {
        const said = stepWords(chose, me, { seat: seatName, object })
        const words = back !== undefined && paying?.includes(back) === true ? payingWords(said) : said
        const again = 'Modes' in chose && saidAgain(words.full, asked)
        if (again && back === undefined) return null
        const pill = (
          <span className="step-pill">
            <span className="truncate">
              <SymbolText text={again ? OTHER_MODE : words.short} />
            </span>
          </span>
        )
        return (
          // The place in the announcement is what a step is.
          <li key={index} className="flex min-w-0 shrink-0">
            {back === undefined ? (
              <span
                data-slot="prompt-step"
                data-closed=""
                className="step-chip"
                title={`${words.full}. This cannot be chosen again.`}
              >
                {pill}
              </span>
            ) : (
              <button
                type="button"
                data-slot="prompt-step"
                className="step-chip"
                title={`${words.full}. Press to choose again.`}
                aria-label={`${words.full}. Choose again.`}
                aria-keyshortcuts={index === steps.length - 1 ? 'Backspace' : undefined}
                onClick={() => answer({ Back: back })}
              >
                {pill}
              </button>
            )}
          </li>
        )
      })}
      {children !== undefined && children !== null ? (
        <li className="flex shrink-0 items-center">{children}</li>
      ) : null}
    </ol>
  )
}
