/** The words of the response clock: what the server does when it runs out, and how long is left. */
import type { DecisionKind } from '@/protocol/generated'
import { decisionName } from '../turnText'
import type { DecisionName } from '../turnText'

/** What a clock counts down for: a decision kind, or a kind whose answer at zero depends on its options. */
export type ClockKind =
  | 'LoopDraw'
  | 'R706Ignore'
  | DecisionName
  | 'Unknown'
  | 'ChooseModeCancel'
  | 'ChooseCardsNone'
  | 'ChooseNumberCancel'
  | 'PayManaCancel'
  | 'ChooseCostsCancel'
  | 'RemoveCountersCancel'

/**
 * The clock kind of a decision: a choice of modes that can be backed out of is told apart, since the server takes the
 * cast back for it, and so is a choice of cards that may be none, since the server then chooses none, and a number,
 * a payment, a choice of costs and counters to remove that can be backed out of.
 */
export function clockKind(kind: DecisionKind): ClockKind {
  if ('ChooseMode' in kind && kind.ChooseMode.can_cancel) return 'ChooseModeCancel'
  if ('ChooseCards' in kind && kind.ChooseCards.min === 0) return 'ChooseCardsNone'
  if ('ChooseNumber' in kind && kind.ChooseNumber.can_cancel === true) return 'ChooseNumberCancel'
  if ('PayMana' in kind && kind.PayMana.can_cancel === true) return 'PayManaCancel'
  if ('ChooseCosts' in kind && kind.ChooseCosts.can_cancel) return 'ChooseCostsCancel'
  if ('RemoveCounters' in kind && kind.RemoveCounters.can_cancel === true) return 'RemoveCountersCancel'
  if ('Loop' in kind && kind.Loop.can_draw) return 'LoopDraw'
  if ('R706ChooseDice' in kind && kind.R706ChooseDice.purpose === 'Ignore') return 'R706Ignore'
  return decisionName(kind)
}

/** What the server answers for a seat whose clock ran out, by kind: as the countdown puts it and as it is announced. */
const AT_ZERO: Partial<Record<ClockKind, { countdown: string; announced: string }>> = {
  Mulligan: { countdown: 'Keeping this hand for you', announced: 'keeps your hand for you' },
  BottomCards: {
    countdown: 'Putting the first cards on the bottom for you',
    announced: 'puts the first cards of your hand on the bottom for you',
  },
  Discard: {
    countdown: 'Discarding the first cards for you',
    announced: 'discards the first cards of your hand for you',
  },
  DeclareAttackers: { countdown: 'Declaring no attacks', announced: 'declares no attackers for you' },
  ChooseReplacement: {
    countdown: 'Choosing the first effect for you',
    announced: 'chooses the first effect for you',
  },
  DivideAmount: { countdown: 'Dividing it evenly for you', announced: 'divides it evenly for you' },
  RemoveCounters: {
    countdown: 'Removing the first counters for you',
    announced: 'removes the first counters for you',
  },
  RemoveCountersCancel: { countdown: 'Cancelling for you', announced: 'cancels for you' },
  Priority: { countdown: 'Passing for you', announced: 'passes for you' },
  Loop: { countdown: 'Stopping the loop for you', announced: 'stops the loop for you' },
  LoopDraw: { countdown: 'Letting the loop run: a draw', announced: 'lets the loop run for you: a draw' },
  DeclareBlockers: { countdown: 'Declaring no blocks', announced: 'declares no blocks for you' },
  R509BlockPiles: { countdown: 'Leaving every pile empty', announced: 'leaves every pile empty for you' },
  P170aAssignSectors: {
    countdown: 'Spreading them over the sectors',
    announced: 'spreads them over the sectors for you',
  },
  R706ChooseDice: { countdown: 'Keeping the results for you', announced: 'keeps the results for you' },
  R706Ignore: { countdown: 'Ignoring the first roll for you', announced: 'ignores the first roll for you' },
  ChooseTargets: { countdown: 'Choosing no targets', announced: 'chooses no targets for you' },
  OrderTriggers: { countdown: 'Ordering the triggers for you', announced: 'orders the triggers for you' },
  YesNo: { countdown: 'Answering no for you', announced: 'answers no for you' },
  ChooseOption: {
    countdown: 'Choosing the first option for you',
    announced: 'chooses the first option for you',
  },
  ChooseMode: { countdown: 'Choosing the first mode for you', announced: 'chooses the first mode for you' },
  ChooseModeCancel: { countdown: 'Cancelling for you', announced: 'cancels for you' },
  ChooseCards: {
    countdown: 'Choosing the first cards for you',
    announced: 'chooses the first cards for you',
  },
  ChooseCardsNone: { countdown: 'Choosing no cards for you', announced: 'chooses no cards for you' },
  OrderCards: { countdown: 'Keeping the order for you', announced: 'keeps the order for you' },
  Scry: { countdown: 'Keeping every card on top for you', announced: 'keeps every card on top for you' },
  ChooseNumber: {
    countdown: 'Choosing the smallest number for you',
    announced: 'chooses the smallest number for you',
  },
  ChooseNumberCancel: { countdown: 'Cancelling for you', announced: 'cancels for you' },
  ChooseName: {
    countdown: 'Naming a card nobody plays for you',
    announced: 'names a card nobody plays for you',
  },
  PayMana: {
    countdown: "Paying with the game's choice of sources",
    announced: 'pays with its own choice of sources for you',
  },
  PayManaCancel: { countdown: 'Cancelling for you', announced: 'cancels for you' },
  AssignDamage: {
    countdown: 'Assigning lethal damage in order',
    announced: 'assigns lethal damage in order for you',
  },
  ChooseCosts: { countdown: 'Choosing no optional cost', announced: 'chooses no optional cost for you' },
  ChooseCostsCancel: { countdown: 'Cancelling for you', announced: 'cancels for you' },
}

/** What the server does at zero, as the countdown puts it: "Passing for you". */
export const atZero = (kind: ClockKind): string => AT_ZERO[kind]?.countdown ?? 'The game goes on without you'

/** The countdown in plain words: "Passing for you in 7 s". */
export const clockText = (kind: ClockKind, seconds: number): string => `${atZero(kind)} in ${seconds} s`

/** What a screen reader hears once when the clock starts: "You have 10 seconds; after that the game passes for you." */
export function clockAnnouncement(kind: ClockKind, seconds: number): string {
  const unit = seconds === 1 ? 'second' : 'seconds'
  return `You have ${seconds} ${unit} to answer; after that the game ${AT_ZERO[kind]?.announced ?? 'goes on without you'}.`
}

/** Whole seconds shown for `leftMs`: the number counts down to 1 while any time is left. */
export function secondsLeft(leftMs: number): number {
  return Math.max(0, Math.ceil(leftMs / 1000))
}

/** The last seconds, when the countdown is drawn as urgent (it also says so in words, never by colour alone). */
export const URGENT_SECONDS = 3
