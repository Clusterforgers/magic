/** The words and rules of the prompts that choose cards from a list and put cards in order. */
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { typeLine } from '../cardModel'
import { numberWord } from './choiceText'
import { countOf } from './combatText'
import { ordinal } from './orderText'

/** Past this many cards on offer a list gets a search box. */
export const FILTER_FROM = 12

/** Past this many a search of a library gets one: fewer are all in sight, each with its number. */
export const SEARCH_FROM = 6

/** The cards on offer, each once, in the order offered. */
export function distinctCards(from: readonly ObjectId[]): ObjectId[] {
  return [...new Set(from)]
}

/** The fewest and most cards that may be chosen. */
export interface Bounds {
  lo: number
  hi: number
}

/** What the engine asked for, held to the `total` cards on offer, so a prompt can never ask for more than it shows. */
export function boundsOf(min: number, max: number, total: number): Bounds {
  const hi = Math.min(max, total)
  return { lo: Math.min(min, hi), hi }
}

/** Whether `count` cards may be confirmed. */
export function countFits(count: number, { lo, hi }: Bounds): boolean {
  return count >= lo && count <= hi
}

/**
 * The cards chosen after a press on `id`: a chosen card is taken back; with room for one a press on another card
 * changes the choice; with room for several a full choice stays as it is (the very same list). Order of choosing is kept.
 */
export function pressedCard(chosen: readonly ObjectId[], id: ObjectId, hi: number): readonly ObjectId[] {
  if (chosen.includes(id)) return chosen.filter((card) => card !== id)
  if (hi === 1) return [id]
  return chosen.length < hi ? [...chosen, id] : chosen
}

/** The verbs a choice of cards opens with, each with what choosing nothing is called. */
const NONE_BY_VERB: Readonly<Record<string, string>> = {
  search: 'Find nothing',
  find: 'Find nothing',
  cast: 'Cast nothing',
  play: 'Play nothing',
  begin: 'Begin without',
}

/** Verbs that say as well what is done with none: "Sacrifice none". */
const VERBS =
  /^(?:sacrifice|discard|untap|tap|put|return|exile|reveal|destroy|goad|move|remove|copy|attach|keep|mill|splice|vote)$/u

/**
 * The answer that takes nothing, for the question `text`: what a permanent does that may enter as a copy, else the verb
 * of the question with "none" ("Sacrifice none", "Find nothing"), and "Choose none" where it only chooses.
 */
export function noneLabel(text: string): string {
  if (/ for (?:this|\S.*) to enter as a copy of\.$/u.test(text)) return 'Enter as itself'
  const { verb } = choiceVerb(text)
  const named = NONE_BY_VERB[verb]
  if (named !== undefined) return named
  return VERBS.test(verb) ? `${capital(verb)} none` : 'Choose none'
}

const capital = (word: string): string => `${word.slice(0, 1).toUpperCase()}${word.slice(1)}`

/** The sentence of `text` that is the choice, and its verb. */
function choiceVerb(text: string): { said: string; verb: string } {
  // Of several sentences the one that leaves the number open is the choice: "Reveal the top X cards. You may put …".
  const open = text.split(/(?<=\.) /u).find((said) => /\byou may\b|\bup to\b|\bany number of\b/iu.test(said))
  const said = (open ?? text).replace(/^(?:then )?(?:you may )?/iu, '')
  const purpose = /^choose .*? to (?!\d|one\b|two\b|three\b)(\w+)/iu.exec(said)?.[1]
  return { said, verb: (purpose ?? said.split(/[ ,.]/u)[0] ?? '').toLowerCase() }
}

/** Verbs whose answer is the verb and how many: "Discard 2". */
const COUNTED =
  /^(?:sacrifice|discard|untap|tap|return|exile|reveal|destroy|goad|copy|keep|mill|cast|play|put)$/u

/** Where a "put" puts the cards, as its answer says it. */
const PLACES: readonly (readonly [RegExp, string])[] = [
  [/\bon top of\b/iu, ' on top'],
  [/\bon the bottom of\b/iu, ' on the bottom'],
  [/\bonto the battlefield\b/iu, ' onto the battlefield'],
  [/\binto your graveyard\b/iu, ' into your graveyard'],
]

/**
 * The answer that goes on with `count` of what the question `text` chooses: what is done and with how many ("Discard 2",
 * "Put 2 on top", "Take 1" for a search); null where its words name nothing that fits a button.
 */
export function takeLabel(text: string, count: number): string | null {
  const { said, verb } = choiceVerb(text)
  if (count === 0 || / for (?:this|\S.*) to enter as a copy of\.$/u.test(text)) return null
  if (verb === 'search' || verb === 'find') return `Take ${count}`
  if (!COUNTED.test(verb)) return null
  if (verb !== 'put') return `${capital(verb)} ${count}`
  // What becomes of the rest stands after a semicolon.
  const put = said.split(';')[0] ?? said
  if (/\binto your hand\b/iu.test(put)) return `Take ${count}`
  const place = PLACES.find(([words]) => words.test(put))?.[1]
  return place === undefined ? null : `Put ${count}${place}`
}

const cardWord = (n: number): string => (n === 1 ? 'card' : 'cards')

/** The sentence for a choice that came without words of its own, from the fewest and most. */
export function cardsTitle({ lo, hi }: Bounds, total: number): string {
  if (total === 0) return 'There is nothing to choose.'
  if (hi === 0) return 'No card can be chosen.'
  if (lo === hi) return hi === 1 ? 'Choose a card.' : `Choose ${numberWord(hi)} cards.`
  if (lo === 0 && hi === total) return 'Choose any number of the cards.'
  if (lo === 0) return `Choose up to ${numberWord(hi)} ${cardWord(hi)}.`
  if (hi === total) return `Choose at least ${numberWord(lo)} ${cardWord(lo)}.`
  return `Choose ${numberWord(lo)} to ${numberWord(hi)} cards.`
}

/** The count line: what is asked in numbers, "Choose 1 of 3". */
export function cardsRule({ lo, hi }: Bounds, total: number): string {
  if (total === 0) return 'No cards to choose from'
  if (hi === 0) return 'No card can be chosen'
  if (lo === hi) return `Choose ${hi} of ${total}`
  if (lo === 0 && hi === total) return `Choose any number of ${total}`
  if (lo === 0) return `Choose up to ${hi} of ${total}`
  if (hi === total) return `Choose at least ${lo} of ${total}`
  return `Choose ${lo} to ${hi} of ${total}`
}

/** The keys of the card prompt for a screen reader; `count` is the number of cards in the list. */
export function cardKeysWords(count: number): string {
  if (count === 0) return ''
  if (count === 1) return 'Press 1 to choose it or take it back.'
  if (count <= 9) return `Press 1 to ${count} to choose a card or take it back.`
  return 'Press 1 to 9, or 0, to choose one of the first ten or take it back.'
}

/** The sentence before anything is chosen: who asks and the card's words, or the generic sentence. */
export function cardsAsk(asker: string, title: string): string {
  return `${asker}: ${title}`
}

/**
 * What only a screen reader hears after that sentence: the numbers when the card's words did not say them (`rule` is
 * null when the title is the generic sentence, which does) and the keys.
 */
export function cardsSpoken(rule: string | null, keys: string): string {
  return [rule === null ? '' : `${rule}.`, keys].filter((part) => part !== '').join(' ')
}

/**
 * What is heard once something is chosen: how many, and what is left to do; the question itself stays in view. `unpaid` is
 * why this many pay no cost; it takes the place of the count, which stands beside the answers.
 */
export function cardsProgress(asker: string, chosen: number, { lo, hi }: Bounds, unpaid = ''): string {
  if (hi === 0) return `${asker}: nothing can be chosen. Press Confirm to go on.`
  if (unpaid !== '') return `${asker}: ${chosen < lo ? `choose ${lo - chosen} more. ` : ''}${unpaid}`
  if (chosen < lo) return `${asker}: ${chosen} of ${lo} chosen. Choose ${lo - chosen} more.`
  const head = `${asker}: ${countOf(chosen, 'card')} chosen.`
  if (hi === 1) return `${head} Press Confirm, or choose another card instead.`
  if (chosen >= hi) return `${head} Press Confirm, or take one back.`
  return `${head} Press Confirm, or choose up to ${hi - chosen} more.`
}

/**
 * Whether a card passes the filter: every word of it, ignoring case, is in the card's name, type line or `rules` (its
 * rules text, once read). A card the view does not hold passes only an empty filter.
 */
export function matchesFilter(object: ObjectView | undefined, filter: string, rules = ''): boolean {
  const words = filter
    .toLowerCase()
    .split(/\s+/u)
    .filter((word) => word !== '')
  if (words.length === 0) return true
  if (object === undefined) return false
  const text = `${object.name} ${typeLine(object)} ${rules}`.toLowerCase()
  return words.every((word) => text.includes(word))
}

/** The line beside a filter box: how many cards are in view of how many, and the chosen ones the filter hides. */
export function filterCount(shown: number, total: number, hiddenChosen: number): string {
  const count = `${shown} of ${total}`
  return hiddenChosen === 0 ? count : `${count} · ${hiddenChosen} chosen out of view`
}

/** The title of an order of cards that came without words of its own. */
export function orderTitle(count: number): string {
  return count === 1 ? 'Put the card in order.' : `Put the ${count} cards in order.`
}

/** The sentence above the list: the card's words, then where the card moved last went. */
export function orderSentence(asker: string, title: string, note: string | null): string {
  const head = `${asker}: ${title}`
  return note === null ? head : `${head} ${note}`
}

/** Where a card stands in a list of two or more, for the sentence that follows a move: "first of 3", "2nd of 3"; empty for a card alone. */
export function cardPlaceWords(place: number, count: number): string {
  if (count < 2) return ''
  const word = place === 0 ? 'first' : place === count - 1 ? 'last' : ordinal(place + 1)
  return `${word} of ${count}`
}

/** What only a screen reader hears after the sentence of the order prompt: where the list starts and the keys. */
export const ORDER_KEYS =
  'The top card is first. Alt with the arrow keys moves the focused card; a number key goes to the card at that place.'
