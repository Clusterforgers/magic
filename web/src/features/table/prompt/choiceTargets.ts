/**
 * The target a choice leads to, pressed before the choice is made (`Then::Choices`): "Destroy target artifact" and
 * "Destroy target creature" each take targets of their own, so a press on a creature says which of the two it is. Pure.
 */
import type { Answer, AskingView, ChoiceTargets, Target } from '@/protocol/generated'
import { distinctTargets, sameTarget } from './targetText'

/** The choices of the question that lead to one target; none where the server sends none. */
export function choicesWithTargets(asking: AskingView | undefined): readonly ChoiceTargets[] {
  const then = asking?.as_one?.then
  return then !== undefined && 'Choices' in then ? then.Choices : []
}

/** Every target one of the choices takes, each once. */
export const targetsOfChoices = (choices: readonly ChoiceTargets[]): Target[] =>
  distinctTargets(choices.flatMap(({ options }) => options.legal))

/** The choices that take `target`. */
export const choicesFor = (choices: readonly ChoiceTargets[], target: Target): ChoiceTargets[] =>
  choices.filter(({ options }) => options.legal.some((one) => sameTarget(one, target)))

const together = (choice: Answer, target: Target): Answer => ({
  AsOne: [choice, { ChooseTargets: { Targets: [target] } }],
})

/**
 * What a press on `target` answers: the one choice that takes it with the target. Undefined where several do, and for
 * an optional cost (`asks`), which a press on a card never pays or declines.
 */
export function answerOfTarget(
  choices: readonly ChoiceTargets[],
  target: Target,
  { asks }: { asks: boolean },
): Answer | undefined {
  const [only, ...others] = choicesFor(choices, target)
  return only === undefined || others.length > 0 || asks ? undefined : together(only.choice, target)
}

/** `choice` with the target held for it; alone where none is held or it does not take that one. */
export function answerOfChoice(
  choices: readonly ChoiceTargets[],
  choice: Answer,
  held: Target | null,
): Answer {
  const same = JSON.stringify(choice)
  const own = choices.find((one) => JSON.stringify(one.choice) === same)
  return held !== null && own?.options.legal.some((one) => sameTarget(one, held)) === true
    ? together(choice, held)
    : choice
}
