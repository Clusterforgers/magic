/**
 * Targets that say what X is (`Then::Targets`) and cards that say how often a cost is paid (`Then::Cards`): the server
 * asks for the number and offers its targets or cards with it. The table asks for those, the number is how many are
 * chosen, and the one answer names the number first and the choice after it (CR 601.2b, 601.2c).
 */
import type { Answer, AskingView, Decision, NumberOptions } from '@/protocol/generated'
import type { PendingDecision } from './store'

/** The decision as the table asks it, with the options of the number its targets or cards count. */
export function asShown(
  decision: Decision,
  asking: AskingView | undefined,
): Pick<PendingDecision, 'decision' | 'counts'> {
  const then = asking?.as_one?.then
  if (then === undefined || !('ChooseNumber' in decision.kind)) return { decision }
  const counts = decision.kind.ChooseNumber
  if ('Targets' in then) return { decision: { ...decision, kind: { ChooseTargets: then.Targets } }, counts }
  if ('Cards' in then) return { decision: { ...decision, kind: { ChooseCards: then.Cards } }, counts }
  return { decision }
}

/** `answer` as the server takes it: the targets or cards of a number (`counts`) with the number they make. */
export function asAnswered(counts: NumberOptions | undefined, answer: Answer): Answer {
  if (counts === undefined || typeof answer !== 'object') return answer
  const chosen = chosenIn(answer)
  if (chosen === undefined) return answer
  const number: Answer = { ChooseNumber: { Number: chosen.length } }
  // With none there is nothing more to ask for.
  return chosen.length === 0 ? number : { AsOne: [number, answer] }
}

/** The targets or the cards `answer` chooses; undefined for any other answer. */
function chosenIn(answer: Exclude<Answer, string>): readonly unknown[] | undefined {
  if ('ChooseCards' in answer) return answer.ChooseCards
  if (!('ChooseTargets' in answer)) return undefined
  const { ChooseTargets: chosen } = answer
  return typeof chosen === 'object' && 'Targets' in chosen ? chosen.Targets : undefined
}
