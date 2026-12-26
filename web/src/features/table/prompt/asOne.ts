/**
 * Questions the engine lets be answered as one (`AskingView.as_one`): the colours of several mana made at once, and the
 * same yes or no or small choice about each of several cards. The answer holds one answer for each, in their order. A
 * search whose cards go to two places is parted with it (`Parting`).
 */
import type { Answer, AsOne, AskingView, ChoiceOption, ObjectId } from '@/protocol/generated'
import type { Bounds } from './cardsText'
import { countOf } from './combatText'

/** A search whose first cards go to one place and the others to another. */
export interface Parting {
  /** How many go to the first place. */
  first: number
  /** The places after "goes": "onto the battlefield tapped", "into your hand". */
  places: readonly [string, string]
}

/** How the cards of the search asked for are parted; `null` for any other choice of cards. */
export function partingOf(asking: AskingView | undefined): Parting | null {
  const then = asking?.as_one?.then
  const [one, other] = asking?.places ?? []
  if (then === undefined || !('Split' in then) || one === undefined || other === undefined) return null
  return { first: then.Split, places: [one, other] }
}

/** The cards found, in the order they were chosen: the first ones go to the first place, asked for once there are more. */
export function partedAnswer(parting: Parting | null, ids: readonly ObjectId[]): Answer {
  const found: Answer = { ChooseCards: [...ids] }
  if (parting === null || ids.length <= parting.first) return found
  return { AsOne: [found, { ChooseCards: ids.slice(0, parting.first) }] }
}

/** Before a card is chosen: "Find up to 2. The first goes onto the battlefield tapped, the other into your hand." */
export function partingRule({ first, places }: Parting, { lo, hi }: Bounds): string {
  const find = lo === hi ? `Find ${hi}` : lo === 0 ? `Find up to ${hi}` : `Find ${lo} to ${hi}`
  const head = first === 1 ? 'The first goes' : `The first ${first} go`
  return `${find}. ${head} ${places[0]}, the ${hi === first + 1 ? 'other' : 'rest'} ${places[1]}.`
}

/** Where the cards chosen so far go: "Forest goes onto the battlefield tapped, Swamp into your hand." */
export function partedSentence(
  asker: string,
  names: readonly string[],
  parting: Parting,
  most: number,
): string {
  const { first, places } = parting
  const list = (cards: readonly string[]): string => cards.join(' and ')
  const one = names.slice(0, first)
  const rest = names.slice(first)
  const head = `${asker}: ${list(one)} ${one.length === 1 ? 'goes' : 'go'} ${places[0]}`
  if (rest.length > 0) return `${head}, ${list(rest)} ${places[1]}.`
  if (names.length >= most) return `${head}.`
  return `${head}. ${names.length < first ? 'Choose more, or confirm.' : `The next goes ${places[1]}.`}`
}

/** How many of the mana each option gives, by option index. */
export type Mix = readonly number[]

/** The mana given out so far. */
export const mixed = (mix: Mix): number => mix.reduce((sum, count) => sum + count, 0)

/** `mix` with option `index` set to `wanted`, held to what the others leave of `times`. */
export function withMana(mix: Mix, index: number, wanted: number, times: number): Mix {
  const now = mix[index] ?? 0
  const next = Math.max(0, Math.min(wanted, times - (mixed(mix) - now)))
  return next === now ? mix : mix.map((count, at) => (at === index ? next : count))
}

/** All of the mana from one option. */
export const allOf = (index: number, times: number): Answer => ({
  AsOne: Array.from({ length: times }, () => ({ ChooseOption: index })),
})

/** The mana of `mix`, option by option. */
export const mixAnswer = (mix: Mix): Answer => ({
  AsOne: mix.flatMap((count, index) => Array.from({ length: count }, () => ({ ChooseOption: index }))),
})

/** What a kind of mana is called: its colour in small letters. */
export function manaWords(option: ChoiceOption | undefined): string {
  if (option === undefined) return 'mana'
  if ('Color' in option) return option.Color.toLowerCase()
  return 'Label' in option ? option.Label : 'mana'
}

/** "Culling Ritual: add 4 mana. All of one color, or a mix." and what is left once a mix is begun. */
export function manaSentence(asker: string, times: number, given: number): string {
  if (given === 0) return `${asker}: Add ${times} mana, all of one color or a mix.`
  if (given < times) return `${asker}: ${given} of ${times} mana chosen. Choose ${times - given} more.`
  return `${asker}: All ${times} mana chosen. Press Confirm, or change the mix.`
}

/** The choice about each card, by option index: for a yes or no, 1 is yes. */
export type Each = readonly number[]

/** The cards said yes to are no more than can be paid for. */
export function eachFits(each: Each, asOne: AsOne): boolean {
  const most = asOne.most_yes
  return most === undefined || each.filter((choice) => choice === 1).length <= most
}

/** The answers about each card, in the order of the cards. */
export const eachAnswer = (each: Each, yesNo: boolean): Answer => ({
  AsOne: each.map((choice) => (yesNo ? { YesNo: choice === 1 } : { ChooseOption: choice })),
})

/** `each` with the choice about the card at `at` moved on to the next of `count` options, or as it is when it may not. */
export function nextChoice(each: Each, at: number, count: number, asOne: AsOne): Each {
  const next = each.map((choice, place) => (place === at ? (choice + 1) % count : choice))
  return count === 2 && !eachFits(next, asOne) ? each : next
}

/**
 * The question without the name of the one card it was asked about: "Pay 4 life for Forest?" is about each of them. A
 * question that does not name the card stays as it is.
 */
export function aboutEach(text: string, name: string | undefined): string {
  return name === undefined || name === '' ? text : text.replaceAll(name, 'it')
}

/** The sentence over the cards: the question and that it is asked of each. */
export function eachSentence(asker: string, text: string, cards: readonly ObjectId[]): string {
  const ask = text === '' ? 'choose.' : text.charAt(0).toLowerCase() + text.slice(1)
  return `${asker}: For each of ${countOf(cards.length, 'card')}: ${ask}`
}

/** The words of the button that sends the choice: how many of each answer. */
export function eachConfirm(each: Each, labels: readonly string[]): string {
  return labels
    .map((label, index) => ({ label, count: each.filter((choice) => choice === index).length }))
    .filter(({ count }) => count > 0)
    .map(({ label, count }) => `${label} for ${count === each.length ? `all ${count}` : count}`)
    .join(', ')
}
