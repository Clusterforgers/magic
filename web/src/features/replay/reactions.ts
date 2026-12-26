/** Which reactions a replay shows as it moves (docs/replays.md, Reactions). */
import type { ReplayReaction } from '@/protocol/generated'

/** Steps walked at once that still count as watching on: a fast playback may take a few in one frame. */
export const WALK_STEPS = 4
/** How many reactions one move shows, so a crowd's do not cover the table. */
export const MOST_AT_ONCE = 6

/**
 * The reactions to show on the way from step `from` to step `at`: those of every step walked past, those of the step
 * alone after a jump, and none on the way back, where the table undoes what they were about.
 */
export function reactionsBetween(
  reactions: readonly ReplayReaction[],
  from: number,
  at: number,
): ReplayReaction[] {
  if (at === from) return []
  const walked = at > from && at - from <= WALK_STEPS
  if (at === from - 1) return []
  return reactions.filter(({ step }) => step <= at && step > (walked ? from : at - 1)).slice(0, MOST_AT_ONCE)
}
