/**
 * Targets that share an amount, chosen with their shares in one question (`docs/ui-design.md`, Each kind, DivideAmount):
 * the first press takes a target with one of the amount, each further press gives it one more, and nothing is sent until
 * all of it is given out (CR 601.2d).
 */
import type { SharedAmount, Target } from '@/protocol/generated'
import { sameTarget } from './targetText'

/** The chosen targets in the order they were chosen, each with its share. */
export type Shares = readonly (readonly [Target, number])[]

/** The amount and how many targets may have a part of it. */
export interface ShareRule {
  total: number
  min: number
  max: number
}

/** What is given out so far. */
export const givenOf = (shares: Shares): number => shares.reduce((sum, [, share]) => sum + share, 0)

/** The share of `target`, 0 for one that is not chosen. */
export const shareOf = (shares: Shares, target: Target): number =>
  shares.find(([picked]) => sameTarget(picked, target))?.[1] ?? 0

/** What may go to the targets chosen now: what is left, less one for each target that must still be chosen. */
export function spareOf(shares: Shares, { total, min }: ShareRule): number {
  return Math.max(0, total - givenOf(shares) - Math.max(0, min - shares.length))
}

/** Whether another target can join: there is room for it and something left to give it. */
export function joins(shares: Shares, rule: ShareRule): boolean {
  return shares.length < rule.max && givenOf(shares) < rule.total
}

/** Whether the shares can be sent: enough targets, and all of the amount given out. */
export function sharesFit(shares: Shares, { total, min, max }: ShareRule): boolean {
  if (shares.length === 0) return min === 0
  return shares.length >= min && shares.length <= max && givenOf(shares) === total
}

/** `shares` with the share of `target` set to `wanted`, held to what is left; zero takes the target back. */
export function withShare(shares: Shares, target: Target, wanted: number, rule: ShareRule): Shares {
  const now = shareOf(shares, target)
  const next = Math.min(now + spareOf(shares, rule), Math.max(0, Math.round(wanted)))
  if (!Number.isFinite(next) || next === now) return shares
  if (next === 0) return shares.filter(([picked]) => !sameTarget(picked, target))
  return shares.map((entry) => (sameTarget(entry[0], target) ? ([entry[0], next] as const) : entry))
}

/**
 * The shares after a press on `target`: a new target joins with one, a chosen one gets one more, and once nothing is
 * left for it a press takes it back.
 */
export function pressedShare(shares: Shares, target: Target, rule: ShareRule): Shares {
  const now = shareOf(shares, target)
  if (now === 0) return joins(shares, rule) ? [...shares, [target, 1]] : shares
  return spareOf(shares, rule) > 0
    ? withShare(shares, target, now + 1, rule)
    : withShare(shares, target, 0, rule)
}

/** What is left given to the chosen targets as evenly as it goes, the lowest shares first. */
export function restGiven(shares: Shares, rule: ShareRule): Shares {
  if (shares.length < Math.max(1, rule.min)) return shares
  const next = shares.map(([target, share]) => [target, share] as [Target, number])
  for (let left = rule.total - givenOf(shares); left > 0; left -= 1) {
    const least = next.reduce((low, entry) => (entry[1] < low[1] ? entry : low))
    least[1] += 1
  }
  return next
}

/** What is divided: "damage" or "counters", from the engine's words. */
export function sharedNoun(divide: SharedAmount): string {
  return /^Divide \d+ (\S+)/u.exec(divide.text)?.[1] ?? 'points'
}

/** The least share that destroys `target`, or undefined. */
export function lethalFor(
  divide: SharedAmount,
  legal: readonly Target[],
  target: Target,
): number | undefined {
  const at = legal.findIndex((candidate) => sameTarget(candidate, target))
  return divide.lethal?.[at] ?? undefined
}

/** The share as it stands on its target: "2", and "3 · dies" once it is lethal. */
export function shareWords(share: number, lethal: number | undefined): string {
  return lethal !== undefined && share >= lethal ? `${share} · dies` : String(share)
}

/** What a press on a target with `share` does, for its tip: one more, or the target back once none is `spare`. */
export function shareTip(noun: string, lethal: number | undefined, share: number, spare: number): string {
  if (share > 0 && spare === 0) return 'Click to take it back'
  const lead =
    share > 0 ? 'Click to give it 1 more' : `Click to give it 1 ${noun === 'counters' ? 'counter' : noun}`
  if (lethal !== undefined && share >= lethal) return lead
  return lethal === undefined ? lead : `${lead} · ${lethal} destroys it`
}

/** The live sentence: what is divided at first, then what is left to give. */
export function sharesSentence(
  subject: string,
  wording: string,
  noun: string,
  shares: Shares,
  rule: ShareRule,
): string {
  const left = rule.total - givenOf(shares)
  if (shares.length === 0) {
    const among = wording === '' ? 'the targets' : wording
    return `${subject}: Divide ${rule.total} ${noun} among ${among}. Each press gives 1.`
  }
  if (left > 0) {
    const missing = rule.min - shares.length
    const more =
      missing > 0
        ? `Choose ${missing} more ${missing === 1 ? 'target' : 'targets'}.`
        : 'Press a target again to give it more.'
    return `${subject}: ${left} of ${rule.total} ${noun} left. ${more}`
  }
  return `${subject}: All ${rule.total} ${noun} given out. Confirm, or press a target to take it back.`
}
