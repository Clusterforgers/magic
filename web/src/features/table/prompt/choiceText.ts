/** The questions of effects in plain words: who asks, what is asked, which keys answer, and what each answer is called. */
import type { ChoiceOption, ModeBar, ModeOption, ObjectId, PlayerId } from '@/protocol/generated'
import { countOf } from './combatText'
import { withSeatNames } from './seatWords'

/** The keys that choose the first ten entries of a list, in order: 1 to 9, then 0. */
export const NUMBER_KEYS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'] as const

/** The key that chooses the entry at `index` (from 0), if it has one. */
export function numberKey(index: number): string | undefined {
  return NUMBER_KEYS[index]
}

/** Who asks, as a sentence names it: the source by its name, or "A card" while the view does not hold it. */
export function askerWords(name: string | undefined): string {
  return name ?? 'A card'
}

/** What a screen reader is told after a yes-or-no question. */
export const YES_NO_KEYS = 'Press Y for yes or N for no.'

/** The key of a question that only No answers. */
export const NO_KEY = 'Press N for no.'

/** The verbs of a Yes button that act on something of the player's, which may be missing. */
const NEEDS_SOMETHING = /^(put|sacrifice|discard|exile|reveal|return|tap)\b/i

/** Why Yes is greyed: the payment cannot be made, or there is nothing to do it with. */
export function noYesReason(question: string, yes: string): string {
  if (/^pay\b/i.test(yes) || /^pay\b/i.test(question)) return "You can't pay that."
  const verb = NEEDS_SOMETHING.exec(yes) ?? NEEDS_SOMETHING.exec(question)
  return verb === null ? "You can't do that now." : `You have nothing to ${(verb[1] ?? '').toLowerCase()}.`
}

/** The yes-or-no question: the engine's words after the asker, else a plain one. */
export function yesNoSentence(asker: string, text: string): string {
  return `${asker}: ${text === '' ? 'do you want to do this?' : text}`
}

/**
 * The two answers of a yes-or-no question: the verb the server gave ("Draw a card") and "Don't", or the words `other`
 * of a No that does something of its own ("On top", "Under"); else Yes and No.
 */
export function yesNoLabels(verb: string | undefined, other?: string): { yes: string; no: string } {
  return verb === undefined || verb === '' ? { yes: 'Yes', no: 'No' } : { yes: verb, no: other ?? "Don't" }
}

/** The question of a yes that leads to a number, asked with it: "Pay {X}?" is "How much mana do you pay?". */
export function howMuch(question: string): string {
  if (/^pay \{X\}\?$/iu.test(question)) return 'How much mana do you pay?'
  const life = /^pay X (life|\{E\})\?$/iu.exec(question)
  if (life !== null) return `How much ${life[1] === 'life' ? 'life' : 'energy'} do you pay?`
  return question === '' ? 'How much do you pay?' : question
}

/** The button that pays `n`: the verb of the yes with the number in place of its X. */
export function payWords(yes: string | undefined, n: number): string {
  return yes !== undefined && /\bX\b/u.test(yes) ? yes.replace(/\{X\}|\bX\b/u, String(n)) : `Pay ${n}`
}

/** The option question: the engine's words after the asker, else a plain one. */
export function optionSentence(asker: string, text: string): string {
  return `${asker}: ${text === '' ? 'choose one.' : text}`
}

/** The keys that choose from a list of `count` entries, for a screen reader: "Press 1 to 3 to choose." */
export function numberKeysWords(count: number): string {
  if (count <= 1) return 'Press 1 to choose it.'
  if (count === 2) return 'Press 1 or 2 to choose.'
  if (count <= 9) return `Press 1 to ${count} to choose.`
  if (count === 10) return 'Press 1 to 9, or 0, to choose.'
  return 'Press 1 to 9, or 0, to choose one of the first ten.'
}

/** The keys of the mode prompt for a screen reader: they answer when one mode is asked for, else they choose or take back. */
export function modeKeysWords(count: number, single: boolean): string {
  if (single) return numberKeysWords(count)
  const range = count <= 1 ? '1' : count <= 9 ? `1 to ${count}` : '1 to 9, or 0,'
  return `Press ${range} to choose a mode or take it back.`
}

/** The permanent or card an option is, chosen openly or voted for face down; null for any other option. */
export function optionObject(option: ChoiceOption): ObjectId | null {
  if ('Object' in option) return option.Object
  return 'SecretObject' in option ? option.SecretObject : null
}

/** One option as its button names it; the viewer's own seat says so, and a permanent voted for is called by its name. */
export function optionLabel(
  option: ChoiceOption,
  seatName: (seat: PlayerId) => string,
  viewer: PlayerId | null,
  objectName: (id: ObjectId) => string = () => 'a permanent',
): string {
  if ('Object' in option) return objectName(option.Object)
  if ('SecretObject' in option) return objectName(option.SecretObject)
  if ('Player' in option || 'SecretPlayer' in option) {
    const seat = 'Player' in option ? option.Player : option.SecretPlayer
    const name = seatName(seat)
    return seat === viewer ? `${name} (you)` : name
  }
  if ('Color' in option) return option.Color
  if ('Side' in option) return option.Side
  const words = 'Secret' in option ? option.Secret : withSeatNames(option.Label, seatName)
  // A word of the card ("death", "left") opens a button as every other label does.
  return words.charAt(0).toUpperCase() + words.slice(1)
}

/** One mode as its button names it: the card's words for it, with the cost it adds; never its place on the card. */
export function modeLabel(mode: ModeOption): string {
  const name = mode.label ?? 'A mode the card describes'
  const priced = mode.cost ? `${name} (${mode.cost})` : name
  return mode.weight === undefined ? priced : `${'{P}'.repeat(mode.weight)} — ${priced}`
}

/** Why a mode cannot be chosen now, in the fewest words. */
export function barWords(why: ModeBar): string {
  if (typeof why === 'object')
    return why.XTarget.most === 0 ? 'No target for X = 0' : `No target for X up to ${why.XTarget.most}`
  switch (why) {
    case 'Used':
      return 'Already chosen'
    case 'NoTarget':
      return 'No legal target'
    case 'Cost':
      return "Can't pay"
  }
}

/** What choosing a mode takes from the most: its pawprints ({P}), else one. */
export const modeWeight = (mode: ModeOption): number => mode.weight ?? 1

const WORDS = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten']

/** A small number in words, "two"; larger ones as digits. */
export const numberWord = (n: number): string => WORDS[n] ?? String(n)

/** How many modes are asked for: "one mode", "two modes", "up to two modes", "one to three modes". */
export function modeBounds(min: number, max: number, offered = Infinity): string {
  // One is asked as the card does, "choose one".
  if (min === 1 && max === 1) return 'one'
  const modes = (n: number): string => `${numberWord(n)} ${n === 1 ? 'mode' : 'modes'}`
  if (min === max) return modes(max)
  if (min === 0) return `up to ${modes(max)}`
  if (min === 1 && max >= offered) return 'one or more modes'
  return `${numberWord(min)} to ${modes(max)}`
}

/** What a prompt for modes knows when it speaks about the modes chosen so far. */
export interface ModesAsked {
  asker: string
  min: number
  max: number
  repeat: boolean
  /** How many modes the card has. */
  offered?: number
  /** How many modes are chosen so far, a repeated one counted each time; with pawprints, the pawprints they take. */
  chosen: number
  /** The modes are counted in pawprints ("Choose up to five {P} worth of modes"). */
  pawprints?: boolean
  /** None or the most are chosen and no number between ("you may choose two"). */
  noneOrMost?: boolean
}

/** The live sentence of the mode prompt: the question at first, then what is chosen and what is left to do. */
export function modesSentence({
  asker,
  min,
  max,
  repeat,
  offered,
  chosen,
  pawprints,
  noneOrMost,
}: ModesAsked): string {
  if (noneOrMost === true && chosen < max) {
    if (chosen === 0) return `${asker}: choose ${modeBounds(max, max)}, or none.`
    return `${asker}: ${chosen} of ${countOf(max, 'mode')} chosen. Choose ${max - chosen} more, or take it back.`
  }
  if (pawprints) {
    const worth = `${numberWord(max)} {P} worth of modes`
    if (chosen === 0) return `${asker}: choose up to ${worth}, a mode more than once if you like, or none.`
    if (chosen >= max) return `${asker}: ${chosen} {P} chosen. Confirm the modes, or take one back.`
    return `${asker}: ${chosen} {P} chosen. Confirm the modes, or choose up to ${max - chosen} {P} more.`
  }
  if (chosen === 0) {
    const more = repeat && max > 1 ? ', a mode more than once if you like' : ''
    return `${asker}: choose ${modeBounds(min, max, offered)}${more}${min === 0 ? ', or none' : ''}.`
  }
  if (chosen < min) {
    return `${asker}: ${chosen} of ${countOf(min, 'mode')} chosen. Choose ${min - chosen} more.`
  }
  const head = `${asker}: ${countOf(chosen, 'mode')} chosen.`
  if (chosen >= max) return `${head} Confirm the modes, or take one back.`
  return `${head} Confirm the modes, or choose up to ${max - chosen} more.`
}

/**
 * The modes after a press on `index`: a chosen mode is taken back, unless modes may repeat, when it is chosen again. A
 * mode is added only while what the chosen modes take, each by its `weight` (one when absent), leaves room for it.
 */
export function pressedMode(
  chosen: readonly number[],
  index: number,
  { max, repeat, weight = () => 1 }: { max: number; repeat: boolean; weight?: (index: number) => number },
): number[] {
  const room = chosen.reduce((left, mode) => left - weight(mode), max) >= weight(index)
  if (repeat) return room ? [...chosen, index] : [...chosen]
  if (chosen.includes(index)) return chosen.filter((mode) => mode !== index)
  return room ? [...chosen, index] : [...chosen]
}

/** The answer for the modes chosen: their indices in the order they happen, which is the order on the card. */
export function modesAnswer(chosen: readonly number[]): number[] {
  return [...chosen].sort((a, b) => a - b)
}
