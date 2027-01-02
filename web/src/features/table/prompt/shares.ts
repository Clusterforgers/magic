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
  /** Less than the amount may be given out ("distribute up to that many"). */
  upTo?: boolean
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

/** Whether the shares can be sent: enough targets, and all of the amount given out unless less will do. */
export function sharesFit(shares: Shares, { total, min, max, upTo = false }: ShareRule): boolean {
  if (shares.length === 0) return min === 0
  const given = givenOf(shares)
  return shares.length >= min && shares.length <= max && (upTo ? given <= total : given === total)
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

/**
 * What is left given to the chosen targets: first what destroys the ones it still can (`lethal`), the cheapest first,
 * then as evenly as it goes, the lowest shares first, past the ones that are destroyed already.
 */
export function restGiven(
  shares: Shares,
  rule: ShareRule,
  lethal: (target: Target) => number | undefined = () => undefined,
): Shares {
  if (shares.length < Math.max(1, rule.min)) return shares
  const next = shares.map(([target, share]) => ({ target, share, missing: (lethal(target) ?? 0) - share }))
  let left = rule.total - givenOf(shares)
  for (const entry of [...next].sort((a, b) => a.missing - b.missing)) {
    if (entry.missing <= 0 || entry.missing > left) continue
    entry.share += entry.missing
    left -= entry.missing
  }
  const dies = ({ target, share }: { target: Target; share: number }): boolean =>
    share >= (lethal(target) ?? Infinity)
  const open = next.some((entry) => !dies(entry)) ? next.filter((entry) => !dies(entry)) : next
  for (; left > 0; left -= 1) {
    const least = open.reduce((low, entry) => (entry.share < low.share ? entry : low))
    least.share += 1
  }
  return next.map(({ target, share }) => [target, share])
}

/** The button that gives `rest`: what comes of it where every target is then destroyed, else what it does. */
export function restWords(
  shares: Shares,
  rest: Shares,
  total: number,
  lethal: (target: Target) => number | undefined,
): string {
  const dies = ([target, share]: Shares[number]): boolean => share >= (lethal(target) ?? Infinity)
  if (shares.length === 1) return `Give all ${total}`
  return rest !== shares && rest.every(dies)
    ? shares.length === 2
      ? 'Destroy both'
      : `Destroy all ${shares.length}`
    : 'Split the rest'
}

/** What is divided: "damage" or "+1/+1 counters", from the engine's words. */
export function sharedNoun(divide: SharedAmount): string {
  return /^Divide (?:up to )?\d+ (.+?) among /u.exec(divide.text)?.[1] ?? 'points'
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
  if (share > 0 && spare === 0) return 'Press to take it back'
  const lead =
    share > 0 ? 'Press to give it 1 more' : `Press to give it 1 ${noun.replace(/counters$/u, 'counter')}`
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
    return `${subject}: Divide ${rule.upTo === true ? 'up to ' : ''}${rule.total} ${noun} among ${among}. Each press gives 1.`
  }
  if (left > 0) {
    const missing = rule.min - shares.length
    const more =
      missing > 0
        ? `Choose ${missing} more ${missing === 1 ? 'target' : 'targets'}.`
        : rule.upTo === true
          ? 'Press a target again to give it more, or Confirm.'
          : 'Press a target again to give it more.'
    return `${subject}: ${left} of ${rule.total} ${noun} left. ${more}`
  }
  return `${subject}: All ${rule.total} ${noun} given out. Confirm, or press a target to take it back.`
}
