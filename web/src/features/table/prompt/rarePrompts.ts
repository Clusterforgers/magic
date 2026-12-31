import { lazyPart } from '../lazyPart'
import type { DecisionName } from '../turnText'
import type { PromptComponent, PromptProps } from './types'

/** The prompt of kind `K` that `load` imports, loading apart from the table. */
function rare<K extends DecisionName>(load: () => Promise<PromptComponent<K>>) {
  return lazyPart<PromptProps<K>>(load)
}

// Few games ask these (an infinite loop, dice, piles of blockers, Space Beleren's sectors, naming a card, an amount to divide after its targets, counters a cost takes from several permanents, the order of replacement effects): they load after the table.
const LOOP = rare(() => import('./kinds/Loop').then((module) => module.LoopPrompt))
const DICE = rare(() => import('./kinds/R706ChooseDice').then((module) => module.R706ChooseDicePrompt))
const PILES = rare(() => import('./kinds/R509BlockPiles').then((module) => module.R509BlockPilesPrompt))
const NAME = rare(() => import('./kinds/ChooseName').then((module) => module.ChooseNamePrompt))
const DIVIDE = rare(() => import('./kinds/DivideAmount').then((module) => module.DivideAmountPrompt))
const COUNTERS = rare(() => import('./kinds/RemoveCounters').then((module) => module.RemoveCountersPrompt))
const REPLACEMENT = rare(() =>
  import('./kinds/ChooseReplacement').then((module) => module.ChooseReplacementPrompt),
)
const SECTORS = rare(() =>
  import('./kinds/P170aAssignSectors').then((module) => module.P170aAssignSectorsPrompt),
)

/** The prompt of an infinite loop. */
export const LoopPrompt: PromptComponent<'Loop'> = LOOP.Part
/** The prompt of which dice to reroll (CR 706). */
export const R706ChooseDicePrompt: PromptComponent<'R706ChooseDice'> = DICE.Part
/** The prompt of piles of blockers (CR 509). */
export const R509BlockPilesPrompt: PromptComponent<'R509BlockPiles'> = PILES.Part
/** The prompt of naming a card. */
export const ChooseNamePrompt: PromptComponent<'ChooseName'> = NAME.Part
/** The prompt of an amount divided among targets already chosen. */
export const DivideAmountPrompt: PromptComponent<'DivideAmount'> = DIVIDE.Part
/** The prompt of which counters a cost removes from among several permanents. */
export const RemoveCountersPrompt: PromptComponent<'RemoveCounters'> = COUNTERS.Part
/** The prompt of which replacement effect applies first (CR 616). */
export const ChooseReplacementPrompt: PromptComponent<'ChooseReplacement'> = REPLACEMENT.Part
/** The prompt of Space Beleren's sectors. */
export const P170aAssignSectorsPrompt: PromptComponent<'P170aAssignSectors'> = SECTORS.Part

/** Loads the code of every rare prompt; the table calls it once it is idle, so a rare decision draws without a gap. */
export function preloadRarePrompts(): Promise<unknown> {
  return Promise.all(
    [LOOP, DICE, PILES, SECTORS, NAME, DIVIDE, COUNTERS, REPLACEMENT].map((prompt) => prompt.load()),
  )
}
