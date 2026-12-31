import type { DecisionName } from '../turnText'
import { ChooseTargetsPrompt } from './kinds/ChooseTargets'
import { MulliganPrompt } from './kinds/Mulligan'
import { PayManaPrompt } from './kinds/PayMana'
import {
  ChooseNamePrompt,
  ChooseReplacementPrompt,
  LoopPrompt,
  P170aAssignSectorsPrompt,
  R509BlockPilesPrompt,
  R706ChooseDicePrompt,
  DivideAmountPrompt,
  RemoveCountersPrompt,
} from './rarePrompts'
import { PriorityPrompt } from './kinds/Priority'
import { laterPart } from '../later'
import type { PartName } from '../later'
import type { PromptComponent } from './types'

/** The prompt of kind `K` from the code that loads right behind the table's. */
function later<K extends DecisionName>(kind: `${K}Prompt` extends PartName ? K : never): PromptComponent<K> {
  return laterPart(`${kind}Prompt` as PartName).Part as unknown as PromptComponent<K>
}

/**
 * The prompt of every decision kind, one line each; a new kind stops compiling here until it has one. A kind that is
 * not built yet points at a placeholder in `kinds/`, whose body is replaced with the real prompt (this file stays).
 * A turn's own questions are the table's; the others load right behind it (`later.ts`).
 */
export const PROMPTS: { [K in DecisionName]: PromptComponent<K> } = {
  Mulligan: MulliganPrompt,
  BottomCards: later('BottomCards'),
  Priority: PriorityPrompt,
  PayMana: PayManaPrompt,
  DeclareAttackers: later('DeclareAttackers'),
  DeclareBlockers: later('DeclareBlockers'),
  AssignDamage: later('AssignDamage'),
  Discard: later('Discard'),
  ChooseTargets: ChooseTargetsPrompt,
  ChooseMode: later('ChooseMode'),
  ChooseNumber: later('ChooseNumber'),
  ChooseName: ChooseNamePrompt,
  DivideAmount: DivideAmountPrompt,
  RemoveCounters: RemoveCountersPrompt,
  ChooseCards: later('ChooseCards'),
  OrderCards: later('OrderCards'),
  Scry: later('Scry'),
  YesNo: later('YesNo'),
  ChooseOption: later('ChooseOption'),
  ChooseCosts: later('ChooseCosts'),
  OrderTriggers: later('OrderTriggers'),
  ChooseReplacement: ChooseReplacementPrompt,
  Loop: LoopPrompt,
  R706ChooseDice: R706ChooseDicePrompt,
  R509BlockPiles: R509BlockPilesPrompt,
  P170aAssignSectors: P170aAssignSectorsPrompt,
}
