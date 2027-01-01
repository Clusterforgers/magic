/** The words of the Mulligan prompt: what the hand is, what keeping and a mulligan cost and who else is still deciding. */
import type { PlayState } from '@/play/store'
import type { MulliganOptions, PlayerId } from '@/protocol/generated'
import { FREE_NEW_HANDS } from '@/lib/houseRules'
import { cards } from './countedText'

/** What an opening hand leaves to play with: "6 cards (7 dealt, 1 to the bottom), then scry 1". */
function leaves(dealt: number, bottom: number, scry: number): string {
  const left = `${cards(Math.max(0, dealt - bottom))}${bottom === 0 ? '' : ` (${dealt} dealt, ${bottom} to the bottom)`}`
  return `${left}${scry === 0 ? '' : `, then scry ${scry}`}`
}

/** Whether the table's new hands are free however many are taken, so that no count is worth a word. */
const newHandsAreFree = (options: MulliganOptions): boolean =>
  options.can_mulligan &&
  options.free_mulligans >= FREE_NEW_HANDS &&
  options.bottom_if_mulligan <= options.bottom_if_keep &&
  (options.hand_if_mulligan ?? options.hand.length) >= options.hand.length

/**
 * The question, and how many cards keeping and another mulligan leave to play with. The counts come from the engine's
 * options (the format decides which mulligans are free); nothing is worked out here but what is left of a hand.
 */
export function mulliganText(options: MulliganOptions): string {
  const { hand, mulligans_taken: taken, can_mulligan: can } = options
  const { bottom_if_keep: keep, bottom_if_mulligan: next } = options
  if (newHandsAreFree(options))
    return `Keep this hand, or mulligan for a new one? New hands are free: you play with ${leaves(hand.length, keep, options.scry_if_keep ?? 0)} either way.`
  const kept = `Keep: you play with ${leaves(hand.length, keep, options.scry_if_keep ?? 0)}.`
  if (!can) return `Keep this hand? ${kept} You cannot take another mulligan.`
  const size = options.hand_if_mulligan ?? hand.length
  const free = size >= hand.length && next <= keep ? 'free, ' : ''
  const another = taken === 0 ? 'a mulligan' : `mulligan ${taken + 1}`
  return `Keep this hand, or take ${another}? ${kept} Mulligan: ${free}you play with ${leaves(size, next, options.scry_if_mulligan ?? 0)}.`
}

/** The same question for a phone's bar, which has two lines: how many cards each answer leaves. */
export function shortMulliganText(options: MulliganOptions): string {
  const { hand, can_mulligan: can, bottom_if_keep: keep, bottom_if_mulligan: next } = options
  const scries = (count: number): string => (count === 0 ? '' : ` (scry ${count})`)
  const question = `Keep and play with ${cards(Math.max(0, hand.length - keep))}${scries(options.scry_if_keep ?? 0)}?`
  if (!can) return `${question} You cannot take another mulligan.`
  if (newHandsAreFree(options)) return `${question} A mulligan is a free new hand.`
  const size = options.hand_if_mulligan ?? hand.length
  const free = size >= hand.length && next <= keep ? ' is free and' : ''
  return `${question} A mulligan${free} leaves ${Math.max(0, size - next)}${scries(options.scry_if_mulligan ?? 0)}.`
}

/** The other seats that have not finished the opening hand: still deciding to keep, or choosing cards to bottom. */
export function othersDeciding(state: PlayState): PlayerId[] {
  const { view, seat } = state
  if (view === null) return []
  return view.players
    .filter(
      (player) =>
        player.seat !== seat &&
        player.lost === null &&
        (player.mulligan === 'Deciding' || typeof player.mulligan !== 'string'),
    )
    .map((player) => player.seat)
}

/** "Still deciding: Bob and Cara." */
export function decidingText(names: readonly string[]): string {
  const list = [...names]
  const last = list.pop()
  return `Still deciding: ${list.length === 0 ? last : `${list.join(', ')} and ${last}`}.`
}
