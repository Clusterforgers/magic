/**
 * The words on the controls of the Priority prompt, from what the table shows: the step, whose turn it is and the top
 * of the stack. Display only: what a button does is decided by the server and the engine, never by these.
 */
import { sharesTurn } from '@/lib/teams'
import type { PlayState } from '@/play/store'
import type { Step, YieldUntil } from '@/protocol/generated'
import type { DockForm } from '../dockLayout'
import { topOfStack } from './priorityText'

/** What the table shows that the primary button's words depend on. */
export interface PassSituation {
  /** The step of the turn. */
  step: Step
  /** Whether it is the viewer's own turn. */
  yourTurn: boolean
  /** The name of the object on top of the stack, or null when the stack is empty. */
  top: string | null
}

/** What a step is called after the one before it: in full, and in the short form of a narrow dock. */
interface StepWords {
  full: string
  short: string
}

const words = (full: string, short: string = full): StepWords => ({ full, short })

/**
 * What the step after this one is called ("Next: Combat"), by the step a pass leaves; null in the last window of the
 * turn, where only "End turn" moves on. Untap and Cleanup never give priority, so their words are never seen.
 */
const NEXT_STEP: Record<Step, StepWords | null> = {
  Untap: words('Upkeep'),
  Upkeep: words('Draw'),
  Draw: words('Precombat main', 'Main 1'),
  Main1: words('Combat'),
  BeginCombat: words('Declare attackers', 'Attackers'),
  DeclareAttackers: words('Declare blockers', 'Blocks'),
  DeclareBlockers: words('Combat damage', 'Damage'),
  FirstStrikeDamage: words('Combat damage', 'Damage'),
  CombatDamage: words('End of combat', 'End combat'),
  EndCombat: words('Postcombat main', 'Main 2'),
  Main2: words('End step'),
  End: null,
  Cleanup: null,
}

/**
 * Whether this is the last window of the viewer's own turn with an empty stack, where a pass ends the turn. No primary
 * button is drawn there: ending the turn is only ever the "End turn" button, so a Resolve pressed twice never ends it.
 */
export function lastWindow({ step, yourTurn, top }: PassSituation): boolean {
  return top === null && yourTurn && NEXT_STEP[step] === null
}

/** The steps of another player's turn whose primary button names the step after it: whether blocks are still to come. */
const COMBAT_STOPS: ReadonlySet<Step> = new Set(['DeclareAttackers', 'DeclareBlockers'])

/**
 * The label of the primary button, which passes priority once: "Resolve Lightning Bolt" over a spell, on the viewer's
 * turn "Next: Combat", on anybody else's "Next: Declare blockers" at their attack and "Continue" elsewhere; null in the last window of the viewer's turn
 * (`lastWindow`), where no primary button is drawn. Never "pass priority" and never "End turn".
 * A dock without room for whole words (`short`, `compact`) leaves the spell's name to the stack strip, where it is
 * the top chip ("Resolve"), and names the next step in one or two short words ("Next: Attackers").
 */
export function primaryLabel({ step, yourTurn, top }: PassSituation, form: DockForm = 'full'): string | null {
  const whole = form === 'full'
  if (top !== null) return whole ? `Resolve ${top}` : 'Resolve'
  const next = NEXT_STEP[step]
  // Of another player's turn only the attack is walked through step by step: what comes next is the blocks.
  if (!yourTurn && !COMBAT_STOPS.has(step)) return 'Continue'
  if (next === null) return null
  return `Next: ${whole ? next.full : next.short}`
}

/**
 * Whether the "End turn" button is drawn: wherever a yield can run (never under Full Control, which the server does
 * not let a yield run beside), and always in the last window of the viewer's turn, where it is the only way on.
 */
export function endTurnShown(situation: PassSituation, fullControl: boolean): boolean {
  return !fullControl || lastWindow(situation)
}

/**
 * Whether Enter and "End turn" ask for the end-of-turn yield. Under Full Control there is no yield, so both pass once
 * (in the last window that ends the turn as well).
 */
export function enterYields(fullControl: boolean): boolean {
  return !fullControl
}

/** What the menu of ways to pass says about the two keys. */
export const KEY_LEGEND = 'Space passes once, Enter ends the turn'

/** What a screen reader is told about the primary button, which the label does not say. */
export function primaryDescription({ top }: PassSituation): string {
  return top === null ? 'Passes priority.' : `Passes priority; if nobody responds, ${top} resolves.`
}

/** The words of one kind of yield. */
export interface YieldWords {
  /** The button or menu item that asks for it. */
  action: string
  /** What the table is told once it is on. */
  passing: string
  /** What a screen reader hears on the button. */
  description: string
}

/** The words of each yield, which the server holds per seat. */
export const YIELD_WORDS: Record<YieldUntil, YieldWords> = {
  Resolve: {
    action: 'Resolve all',
    passing: 'Passing until the stack is empty',
    description:
      'Passes priority until everything on the stack now has resolved. You are asked again if an opponent adds to it or a trigger of yours goes on it.',
  },
  EndOfTurn: {
    action: 'End turn',
    passing: 'Passing until the end of turn',
    description: 'Passes priority until the turn ends. You are asked again if an opponent adds to the stack.',
  },
  MyTurn: {
    action: 'Pass until my next turn',
    passing: 'Passing until your next turn',
    description:
      'Passes priority until your next turn begins. You are asked again if an opponent adds to the stack.',
  },
  MyTurnThrough: {
    action: 'Pass until my turn',
    passing: 'Passing until your turn; you are asked only real choices',
    description: 'Pass until my turn — only asks when you have a real choice',
  },
}

/**
 * The words of the end-of-turn yield: "End turn" on the viewer's own turn, "Pass turn" on another's, which is not
 * theirs to end; short enough to stand in one row with "Next: Damage" in the dock of a desktop table.
 */
export function endTurnWords(yourTurn: boolean): YieldWords {
  return yourTurn ? YIELD_WORDS.EndOfTurn : { ...YIELD_WORDS.EndOfTurn, action: 'Pass turn' }
}

/** The second line of "End turn" and "Pass turn": how far it goes, or that a teammate who shares the turn plays on. */
export const passReach = (shared: boolean): string => (shared ? 'only you' : 'all steps')

/** What the controls read off the play state: the step, whose turn it is and the stack; wrap in `useShallow`. */
export function passSituation(state: PlayState): PassSituation {
  const { view, seat } = state
  return {
    step: view?.turn.step ?? 'Main1',
    yourTurn: view !== null && seat !== null && sharesTurn(view.house_rules?.teams, seat, view.turn.active),
    top: topOfStack(state)?.name ?? null,
  }
}

/** The fewest objects on the stack at which "Resolve all" stands beside the primary button. */
export const RESOLVE_ALL_FROM = 2

/**
 * Whether "Resolve all" is offered: over a stack of `RESOLVE_ALL_FROM` objects or more, wherever a yield can run
 * (never under Full Control, which the server does not let a yield run beside).
 */
export function resolveAllShown(stackCount: number, fullControl: boolean): boolean {
  return stackCount >= RESOLVE_ALL_FROM && !fullControl
}
