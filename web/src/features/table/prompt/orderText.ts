/**
 * The trigger-order prompt: the list on screen is in resolution order (the top trigger resolves first), while the
 * answer lists the triggers in the order they go on the stack, the last on top. These are the two orders and the words.
 */
import type { PlayerId, TriggerEntry } from '@/protocol/generated'
import { granterName, granterOfOrigin } from '../granter'
import { countOf } from './combatText'

/** The order the engine takes without a choice, as the list shows it: the trigger that triggered last resolves first. */
export function defaultOrder(count: number): number[] {
  return Array.from({ length: count }, (_, index) => count - 1 - index)
}

/** The answer for a list: the same triggers in the order they go on the stack, so the one on top of the list is last. */
export function answerOf(shown: readonly number[]): number[] {
  return [...shown].reverse()
}

/** The list with the row at `place` moved one place up (-1) or down (1); unchanged at either end. */
export function moved<Row>(shown: readonly Row[], place: number, by: -1 | 1): Row[] {
  const next = [...shown]
  const to = place + by
  const [one, other] = [next[place], next[to]]
  if (one === undefined || other === undefined) return next
  next[place] = other
  next[to] = one
  return next
}

/** The list with the row at `place` put first and the rows before it one place down. */
export function putFirst<Row>(shown: readonly Row[], place: number): Row[] {
  const row = shown.slice(place, place + 1)
  return [...row, ...shown.filter((_, at) => at !== place)]
}

/** Whether `shown` is the default order of its triggers. */
export function isDefaultOrder(shown: readonly number[]): boolean {
  const normal = defaultOrder(shown.length)
  return shown.every((entry, place) => entry === normal[place])
}

/**
 * How each trigger is told apart in the list: its source, then what it waits for in the words of a card ("When it
 * enters the battlefield"), or its ability number when the engine gave no words. Triggers that still read the same
 * are numbered in the order they triggered, so a label stays with its trigger when the list is rearranged.
 */
export function triggerLabels(
  entries: readonly TriggerEntry[],
  names: readonly (string | undefined)[],
  about: readonly string[] = [],
): string[] {
  const plain = entries.map((entry, index) => {
    // The Ring's ability is the Ring's, whoever bears it.
    const granter = granterOfOrigin(entry.origin)
    const name = granter === undefined ? (names[index] ?? 'A card') : granterName(granter)
    const when = entry.when ?? ''
    const whom = about[index] ?? ''
    return `${name}: ${when === '' ? `ability ${entry.ability + 1}` : when}${whom === '' ? '' : `, ${whom}`}`
  })
  const total = new Map<string, number>()
  for (const label of plain) total.set(label, (total.get(label) ?? 0) + 1)
  const seen = new Map<string, number>()
  return plain.map((label) => {
    if ((total.get(label) ?? 0) < 2) return label
    const nth = (seen.get(label) ?? 0) + 1
    seen.set(label, nth)
    return `${label} (${nth})`
  })
}

/** What a trigger says: who triggered, on what event, and what the trigger does. */
function words(entry: TriggerEntry, name: string | undefined): string {
  const { when, text, origin, ability } = entry
  return JSON.stringify([name, when, text, origin, text === undefined ? ability : null])
}

/** What tells two triggers apart: what they say and the object, the player and the amount of their events. */
function sameness(entry: TriggerEntry, name: string | undefined): string {
  return JSON.stringify([words(entry, name), entry.controller, entry.cause, entry.player, entry.amount])
}

/**
 * Whose each trigger is where it is a teammate's ("Ben's"), and whom or how much it is about ("for Anna", "for 5",
 * "for Anna, 5") where another of the list says the same words about someone else or another amount; empty for the rest.
 */
export function aboutWords(
  entries: readonly TriggerEntry[],
  names: readonly (string | undefined)[],
  seatName: (seat: PlayerId) => string,
): string[] {
  const said = entries.map((entry, index) => words(entry, names[index]))
  return entries.map((entry, index) => {
    const alike = entries.filter((_, other) => said[other] === said[index])
    const parts = [
      ...(entry.player !== undefined && alike.some((other) => other.player !== entry.player)
        ? [seatName(entry.player)]
        : []),
      ...(entry.amount !== undefined && alike.some((other) => other.amount !== entry.amount)
        ? [String(entry.amount)]
        : []),
    ]
    const whose = entry.controller === undefined ? [] : [`${seatName(entry.controller)}'s`]
    return [...whose, ...(parts.length === 0 ? [] : [`for ${parts.join(', ')}`])].join(', ')
  })
}

/**
 * The rows of a list: equal triggers that stand next to each other are one row, in the order of `shown`; `apart` gives
 * each trigger its own.
 */
export function rowsOf(
  shown: readonly number[],
  entries: readonly TriggerEntry[],
  names: readonly (string | undefined)[],
  apart: boolean,
): number[][] {
  const rows: number[][] = []
  let last: string | null = null
  for (const at of shown) {
    const entry = entries[at]
    const same = entry === undefined || names[at] === undefined ? null : sameness(entry, names[at])
    const row = rows.at(-1)
    if (!apart && row !== undefined && same !== null && same === last) row.push(at)
    else rows.push([at])
    last = same
  }
  return rows
}

/** The label of a row: its trigger's, or what its `count` equal triggers share with how many they are. */
export function rowLabel(label: string, count: number): string {
  return count === 1 ? label : `${label.replace(/ \(\d+\)$/u, '')} (${count} times)`
}

/** "1st", "2nd", "3rd", "4th", "11th", "21st". */
export function ordinal(n: number): string {
  const tens = n % 100
  if (tens >= 11 && tens <= 13) return `${n}th`
  return `${n}${['th', 'st', 'nd', 'rd'][n % 10] ?? 'th'}`
}

/** Where a trigger stands in the list, for the sentence that follows a move: "now 2nd of 3", "now 1st of 3, resolves first". */
export function placeWords(place: number, count: number): string {
  const tail = place === 0 ? ', resolves first' : place === count - 1 ? ', resolves last' : ''
  return `now ${ordinal(place + 1)} of ${count}${tail}`
}

const PLACE_WORDS = [
  'first',
  'second',
  'third',
  'fourth',
  'fifth',
  'sixth',
  'seventh',
  'eighth',
  'ninth',
  'tenth',
]

/** A place among `count` in a word: "first", "second", "last". */
export function whichWord(place: number, count: number): string {
  if (count > 1 && place === count - 1) return 'last'
  return PLACE_WORDS[place] ?? ordinal(place + 1)
}

/** What an order of `count` triggers asks: the rows below carry the numbers. */
const whichFirst = (count: number): string => `Which of your ${countOf(count, 'trigger')} happens first?`

/** The sentence over a list pressed in order, `picked` of the triggers pressed so far. */
export function pressSentence(count: number, picked: number): string {
  const head = whichFirst(count)
  return picked === 0 ? `${head} Press them in the order you want.` : head
}

/** The sentence above the list. */
export function orderSentence(count: number, note: string | null): string {
  return note === null ? whichFirst(count) : `${whichFirst(count)} ${note}`
}
