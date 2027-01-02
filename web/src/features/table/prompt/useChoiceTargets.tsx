import { useCallback, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import type { Answer, ChoiceTargets, ObjectId, Target } from '@/protocol/generated'
import { usePublishDefenders } from '../combat/defender'
import { useSeatNamer } from '../names'
import {
  answerOfChoice,
  answerOfTarget,
  choicesFor,
  choicesWithTargets,
  targetsOfChoices,
} from './choiceTargets'
import { markCards, useCardMarks } from './marks'
import type { CardNotes } from './marks'
import { useOwnCardIds } from './ownCards'
import { usePrompt } from './PromptContext'
import { sameTarget } from './targetText'
import { useTargetTips } from './targetTip'
import { useObjects } from './useCombatNames'

const NO_NOTES: CardNotes = new Map()

interface MarksProps {
  choices: readonly ChoiceTargets[]
  held: Target | null
  onTarget: (target: Target) => void
  words: (choice: Answer) => string
}

/** Marks the targets of every choice on the table and the seats for as long as the question is asked. */
function ChoiceTargetMarks({ choices, held, onTarget, words }: MarksProps) {
  const { id } = usePrompt()
  const own = useOwnCardIds()
  const legal = useMemo(() => targetsOfChoices(choices), [choices])
  const ids = useMemo(
    () => legal.flatMap((target): ObjectId[] => ('Object' in target ? [target.Object.id] : [])),
    [legal],
  )
  const heldId = held !== null && 'Object' in held ? held.Object.id : undefined
  const marks = useMemo(() => markCards(own, ids, heldId === undefined ? [] : [heldId]), [own, ids, heldId])
  useCardMarks(
    marks,
    (pressed) => {
      const target = legal.find((one) => 'Object' in one && one.Object.id === pressed)
      if (target !== undefined) onTarget(target)
    },
    { toggles: true },
  )
  const seats = useMemo(() => legal.flatMap((target) => ('Player' in target ? [target.Player] : [])), [legal])
  usePublishDefenders(seats, held !== null && 'Player' in held ? held.Player : null, (seat) =>
    onTarget({ Player: seat }),
  )
  const say = useCallback(
    (target: Target) =>
      `Press to target · ${choicesFor(choices, target)
        .map(({ choice }) => words(choice))
        .join(' or ')}`,
    [choices, words],
  )
  useTargetTips(id, legal, NO_NOTES, say)
  return null
}

/** A question whose choices lead to a target, which may be pressed first. */
export interface ChoiceTargetsApi {
  /** Draws nothing and marks the targets; to be rendered beside the question. */
  marks: ReactNode
  /** What to add to the question: that a target may be pressed, or which one is held. */
  said: string
  /** Answers `choice`, with the target held where it takes it. */
  choose: (choice: Answer) => void
  /** Whether `choice` takes the target held; true while none is. */
  fits: (choice: Answer) => boolean
}

/**
 * Lets a press on a target answer a mode, a way to cast or an optional cost (`choiceTargets.ts`). A target that only one
 * choice takes answers both at once; one that several take is held, and the choice pressed next takes it. `asks` keeps
 * every target for the choice (an optional cost); `words` names a choice.
 */
export function useChoiceTargets(words: (choice: Answer) => string, asks = false): ChoiceTargetsApi {
  const { answer, asking } = usePrompt()
  const choices = useMemo(() => choicesWithTargets(asking), [asking])
  const [held, setHeld] = useState<Target | null>(null)
  const seatName = useSeatNamer()
  const [object] = useObjects(
    useMemo(() => (held !== null && 'Object' in held ? [held.Object.id] : []), [held]),
  )
  const onTarget = (target: Target): void => {
    const whole = answerOfTarget(choices, target, { asks })
    if (whole !== undefined) void answer(whole)
    else setHeld((now) => (now !== null && sameTarget(now, target) ? null : target))
  }
  const name = held === null ? '' : 'Player' in held ? seatName(held.Player) : (object?.name ?? 'an object')
  return {
    marks:
      choices.length === 0 ? null : (
        <ChoiceTargetMarks choices={choices} held={held} onTarget={onTarget} words={words} />
      ),
    said: choices.length === 0 ? '' : held === null ? 'Or press its target.' : `Target: ${name}.`,
    choose: (choice) => void answer(answerOfChoice(choices, choice, held)),
    fits: (choice) => held === null || answerOfChoice(choices, choice, held) !== choice,
  }
}
