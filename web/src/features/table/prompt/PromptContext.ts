import { createContext, useContext } from 'react'
import type {
  Answer,
  AskingView,
  Decision,
  DecisionId,
  NumberOptions,
  ObjectId,
  YesNoOptions,
} from '@/protocol/generated'
import type { DecisionName } from '../turnText'

/** The cards a prompt has selected, in the order they were chosen. Empty again whenever the decision changes. */
export interface Selection {
  ids: ReadonlySet<ObjectId>
  has(id: ObjectId): boolean
  /** Adds the card, or removes it when it is selected already. */
  toggle(id: ObjectId): void
  /** Replaces the selection. */
  set(ids: Iterable<ObjectId>): void
  clear(): void
}

/** What every prompt gets from the host. */
export interface PromptApi {
  /** The id the answer echoes; a new id gives the prompt a fresh start. */
  id: DecisionId
  /** The kind's name, such as `Priority`; the key as sent for a kind this version does not know. */
  name: DecisionName | (string & {})
  decision: Decision
  /** The spell or ability that asks, when the server named one. */
  asking?: AskingView
  /** The clause of the card the question is about now, where it has moved on from the one it opened with; null for none. */
  clause?: readonly [number, number] | null
  /** The steps, by their way back, whose card pays for the play; the others of a joint question are aimed at. */
  paying?: readonly number[]
  /** The options of the X that the targets asked for count, when they are asked in its place. */
  counts?: NumberOptions
  /** The "you may" that the cards asked for stand for: choosing them is its yes, and No is an answer beside them. */
  may?: YesNoOptions
  /**
   * Sends the answer, once: false when the connection refused it, when this decision was already answered, or when
   * the server has moved on to another decision.
   */
  answer(answer: Answer): boolean
  selection: Selection
  /** Set while equal triggers wait behind the one that asks: how many ask, and whether the answer stands for them all. */
  same?: { times: number; all: boolean; choose: (all: boolean) => void }
}

/** Provided by `PromptHost` around the prompt of the decision this seat faces. */
export const PromptContext = createContext<PromptApi | null>(null)

/** The decision being answered, its once-only `answer` and the shared card selection; throws outside a prompt. */
export function usePrompt(): PromptApi {
  const value = useContext(PromptContext)
  if (value === null) throw new Error('usePrompt must be used inside a prompt')
  return value
}
