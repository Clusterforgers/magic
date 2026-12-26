/** How the moments of a replay play: each with a short lead-in, slowly enough to follow, and a pause on what happened. */
import type { ReplayMoment } from '@/protocol/generated'

/** How long a step of a lead-in shows. */
export const LEAD_MS = 1100
/** How long the first picture after a jump shows, to find one's way at the table. */
export const ARRIVE_MS = 1600
/** How long what happened stays. */
export const HOLD_MS = 3200

/** A run of steps that plays without a jump, and the steps in it that show what happened. */
export interface Stretch {
  from: number
  to: number
  holds: readonly number[]
}

/** The stretch of one moment, from a step before it began. */
export function stretchOf({ from, to }: Pick<ReplayMoment, 'from' | 'to'>, last: number): Stretch {
  const end = Math.min(last, to)
  return { from: Math.max(0, Math.min(from, end) - 1), to: end, holds: [end] }
}

/** What the highlights play: the stretches of the moments in order, those that touch as one. */
export function stretchesOf(moments: readonly ReplayMoment[], last: number): Stretch[] {
  const all = moments.map((one) => stretchOf(one, last)).sort((one, other) => one.from - other.from)
  const joined: Stretch[] = []
  for (const next of all) {
    const before = joined.at(-1)
    if (before !== undefined && next.from <= before.to + 1) {
      joined[joined.length - 1] = {
        from: before.from,
        to: Math.max(before.to, next.to),
        holds: [...new Set([...before.holds, ...next.holds])].sort((one, other) => one - other),
      }
    } else joined.push(next)
  }
  return joined
}

/** The step the highlights begin at when asked for at `step`: the stretch that is there or comes next, else the first. */
export function firstOf(stretches: readonly Stretch[], step: number): number {
  const next = stretches.find((one) => one.to > step)
  if (next === undefined) return stretches[0]?.from ?? step
  return Math.max(next.from, step)
}

/** The step after `step` and how long `step` shows first; null `to` at the end of the last stretch. */
export function nextOf(stretches: readonly Stretch[], step: number): { to: number | null; after: number } {
  const at = stretches.findIndex((one) => one.from <= step && step <= one.to)
  const here = stretches[at]
  if (here === undefined) return { to: null, after: 0 }
  const after = here.holds.includes(step) ? HOLD_MS : step === here.from ? ARRIVE_MS : LEAD_MS
  return { to: step < here.to ? step + 1 : (stretches[at + 1]?.from ?? null), after }
}

/** The moment that `step` shows: the one whose stretch holds it, the one that ends first. */
export function momentAt(
  moments: readonly ReplayMoment[],
  step: number,
  last: number,
): ReplayMoment | undefined {
  return moments.find((one) => {
    const { from, to } = stretchOf(one, last)
    return from <= step && step <= to
  })
}

/** The moment before or after `step`. */
export function momentBeside(
  moments: readonly ReplayMoment[],
  step: number,
  by: 1 | -1,
  last: number,
): ReplayMoment | undefined {
  if (by === 1) return moments.find((one) => stretchOf(one, last).from > step)
  return moments.findLast((one) => stretchOf(one, last).to < step)
}
