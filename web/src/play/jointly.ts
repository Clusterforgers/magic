/**
 * Targets that say what X is (`Then::Targets`): the server asks for X and offers its targets with it. The table asks
 * for the targets, X is how many are chosen, and the one answer names X first and the targets after it (CR 601.2b,
 * 601.2c).
 */
import type { Answer, AskingView, Decision, NumberOptions } from '@/protocol/generated'
import type { PendingDecision } from './store'

/** The decision as the table asks it, with the options of the X its targets count. */
export function asShown(
  decision: Decision,
  asking: AskingView | undefined,
): Pick<PendingDecision, 'decision' | 'counts'> {
  const then = asking?.as_one?.then
  if (then === undefined || !('Targets' in then) || !('ChooseNumber' in decision.kind)) return { decision }
  return {
    decision: { ...decision, kind: { ChooseTargets: then.Targets } },
    counts: decision.kind.ChooseNumber,
  }
}

/** `answer` as the server takes it: the targets of an X (`counts`) with the X they make. */
export function asAnswered(counts: NumberOptions | undefined, answer: Answer): Answer {
  if (counts === undefined || typeof answer !== 'object' || !('ChooseTargets' in answer)) return answer
  const chosen = answer.ChooseTargets
  const number = (x: number): Answer => ({ ChooseNumber: { Number: x } })
  if (typeof chosen !== 'object' || !('Targets' in chosen)) return answer
  const x = chosen.Targets.length
  // With X 0 there is no target to ask for.
  return x === 0 ? number(0) : { AsOne: [number(x), answer] }
}
