/**
 * Equal triggers that wait together ask the same question one after the other (`AskingView.same`): whether one answer
 * stands for all of them, and what the seat chose for the group so far.
 */
import type { AskingView } from '@/protocol/generated'
import type { DecisionName } from '../turnText'

/** How many equal triggers ask `asking`'s question, the one that asks among them; 1 for a question that stands alone. */
export const timesAsked = (asking: AskingView | undefined): number => asking?.same ?? 1

/**
 * Whether one answer stands for all when the seat has not said: for a yes or no, an option or a mode it does. A target
 * is most often another one for each trigger, and what was aimed cannot be taken back.
 */
export const allAtFirst = (name: DecisionName | (string & {})): boolean => name !== 'ChooseTargets'

/** The group the seat chose for last. */
let last: { key: string; times: number; all: boolean } | null = null

const keyOf = (asking: AskingView): string => `${asking.name ?? ''}\n${asking.text ?? ''}`

/** What the seat chose for the group `asking` belongs to: a group that was answered in part is one trigger smaller. */
export function chosenFor(asking: AskingView): boolean | undefined {
  const times = timesAsked(asking)
  return last !== null && last.key === keyOf(asking) && times <= last.times ? last.all : undefined
}

/** Remembers the choice for the group `asking` belongs to. */
export function rememberChoice(asking: AskingView, all: boolean): void {
  last = { key: keyOf(asking), times: timesAsked(asking), all }
}

/** Forgets the choice (tests). */
export function forgetChoice(): void {
  last = null
}
