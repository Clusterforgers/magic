/** The names of the steps, apart from the other words of a turn, for who needs nothing else. */
import type { Step } from '@/protocol/generated'

/** Each step as a player says it. */
export const STEP_LABEL: Record<Step, string> = {
  Untap: 'Untap',
  Upkeep: 'Upkeep',
  Draw: 'Draw',
  Main1: 'Precombat main',
  BeginCombat: 'Beginning of combat',
  DeclareAttackers: 'Declare attackers',
  DeclareBlockers: 'Declare blockers',
  FirstStrikeDamage: 'First-strike damage',
  CombatDamage: 'Combat damage',
  EndCombat: 'End of combat',
  Main2: 'Postcombat main',
  End: 'End step',
  Cleanup: 'Cleanup',
}
