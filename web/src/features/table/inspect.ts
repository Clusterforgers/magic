/**
 * What the card preview says beside its picture, worked out once so nothing is said twice: the rules text of the face
 * shown line by line (an activated ability and a clause left to the table are marks on their printed line, not lines of
 * their own), the facts of the card's state that its picture does not print, and the keywords worth a reminder.
 */
import { mentions, termFor } from '@/lib/glossary'
import type { Term } from '@/lib/glossary'
import type { ManualClause, ObjectView } from '@/protocol/generated'
import {
  abilityText,
  costText,
  counterChips,
  isLethal,
  keywordNames,
  statCounterOf,
  statusWords,
} from './cardModel'
import type { CombatRole } from './cardModel'
import { madeCost } from './manaMade'
import type { Gives } from './manaMade'
import type { ActivatedLine } from './previewText'
import { splitCost } from './rulesText'

/** One line of rules text in the preview. */
export interface RuleLine {
  key: string
  /** The line in the card's words, without a reminder that closes it. */
  text: string
  /** The printed reminder that closes the line, without its parentheses; null when it has none. */
  reminder: string | null
  /** The keyword an activated ability is written under (`Equip {1}`); its `text` then holds the cost and effect in parentheses. */
  keyword?: string
  /** The viewer can activate it now. */
  now: boolean
  /** The clause of this line the engine leaves to the table, with the reason. */
  hand: ManualClause | null
}

/** The rules of a card as the preview lists them. */
export interface Rules {
  /** The printed lines of the face, or the abilities the game tells when the printed text is not known. */
  lines: RuleLine[]
  /** Activated abilities the object has that no printed line holds (granted ones, and all of a card without printed text). */
  extra: ActivatedLine[]
  /** Clauses left to the table that no printed line holds. */
  unplaced: ManualClause[]
}

const REMINDER = /^(.*\S)\s*\(([^()]*)\)$/

/** A line without the parenthesised reminders, in lower case with plain minus signs, so two wordings of one ability compare. */
export function plainLine(text: string): string {
  let out = ''
  let depth = 0
  for (const char of text) {
    if (char === '(') depth += 1
    else if (char === ')') depth = Math.max(0, depth - 1)
    else if (depth === 0) out += char
  }
  return out.replace(/[−–—]/g, '-').replace(/\s+/g, ' ').trim().replace(/\.$/, '').toLowerCase()
}

/** A printed line as a `RuleLine`: a line that is one reminder (a basic land's) loses its parentheses, one that ends in a reminder gives it apart. */
function printedLine(raw: string, at: number): RuleLine {
  const line = raw.trim()
  const whole = line.startsWith('(') && line.endsWith(')') && plainLine(line) === ''
  if (whole) return { key: `p${at}`, text: line.slice(1, -1), reminder: null, now: false, hand: null }
  const found = REMINDER.exec(line)
  const text = found?.[1] ?? line
  return { key: `p${at}`, text, reminder: found?.[2] ?? null, now: false, hand: null }
}

const costOf = (text: string): string => plainLine(splitCost(text).cost)

/** The body of an activated line: the cost and effect, out of a keyword's parentheses. */
const bodyOf = (line: ActivatedLine): string =>
  line.keyword !== undefined && line.text.startsWith(`${line.keyword} (`) && line.text.endsWith(')')
    ? line.text.slice(line.keyword.length + 2, -1)
    : line.text

/** The printed line an activated ability is: the same words, else the same keyword, else the one line with its cost. */
function lineOf(ability: ActivatedLine, lines: readonly RuleLine[], taken: ReadonlySet<number>): number {
  const free = lines.map((_, at) => at).filter((at) => !taken.has(at))
  const words = plainLine(ability.keyword ?? ability.text)
  const same = free.find((at) => plainLine(lines[at]?.text ?? '') === words)
  if (same !== undefined) return same
  const cost = costOf(bodyOf(ability))
  if (ability.keyword !== undefined || cost === '') return -1
  const paid = free.filter((at) => costOf(lines[at]?.text ?? '') === cost)
  return paid.length === 1 ? (paid[0] ?? -1) : -1
}

const squeezed = (text: string): string => text.replace(/\s+/g, ' ').trim().toLowerCase()

/**
 * The rules of `object` for the preview. `printed` is the oracle text of the face shown, or null while it is not known
 * (a token, an ability, a card without a record): the lines are then the abilities the game tells. `activated` are the
 * object's activated abilities (`activatedLines`); each marks the printed line it is, the rest come in `extra`. With
 * `taps` the preview tells what a tap gives in symbols, so a card without printed text lists no mana ability in words.
 */
export function rulesOf(
  object: ObjectView,
  printed: string | null,
  activated: readonly ActivatedLine[],
  manual: readonly ManualClause[],
  taps = false,
): Rules {
  const source = (printed ?? '').split('\n').filter((line) => line.trim() !== '')
  const known = source.length > 0
  const lines: RuleLine[] = known
    ? source.map(printedLine)
    : [...new Set([...(taps ? [] : object.abilities.map(abilityText)), ...(object.token_rules ?? [])])].map(
        (text, at) => ({
          key: `a${at}`,
          text,
          reminder: null,
          now: false,
          hand: null,
        }),
      )
  const taken = new Set<number>()
  const extra: ActivatedLine[] = []
  for (const ability of activated) {
    const at = known ? lineOf(ability, lines, taken) : -1
    const line = lines[at]
    if (line === undefined) {
      extra.push(ability)
      continue
    }
    taken.add(at)
    line.now = ability.now
    if (ability.keyword !== undefined) {
      line.text = ability.text
      line.keyword = ability.keyword
      line.reminder = null
    }
  }
  const unplaced: ManualClause[] = []
  for (const clause of manual) {
    const words = squeezed(clause.text)
    const line = lines.find((each) => {
      const own = squeezed(each.reminder === null ? each.text : `${each.text} (${each.reminder})`)
      return each.hand === null && words !== '' && (own.includes(words) || words.includes(own))
    })
    if (line === undefined || !known) unplaced.push(clause)
    else line.hand = clause
  }
  return { lines, extra, unplaced }
}

/** Every text the rules show, for a search of what they already say. */
const textsOf = (rules: Rules): string[] => [
  ...rules.lines.map((line) => line.text),
  ...rules.extra.map((line) => line.text),
  ...rules.unplaced.map((clause) => clause.text),
]

/**
 * Whether the rules already say what a tap of the source gives, so "Makes" would only repeat them: a line that adds
 * exactly the symbols of every way (`{T}: Add {G}.`), or "one mana of any color" for a source that gives any.
 */
export function manaSaid(gives: Gives, rules: Rules): boolean {
  const adds = textsOf(rules).filter((text) => /\bAdd\b/.test(text))
  if (gives.any && gives.each !== undefined) return false
  if (gives.any) return adds.some((text) => /one mana of any color\.?$/i.test(text.trim()))
  if (gives.ways.length === 0) return false
  return gives.ways.every((way) => adds.some((text) => text.includes(`Add ${costText(madeCost(way.made))}`)))
}

const named = (term: Term, words: string): boolean => term.names.some((name) => name.toLowerCase() === words)

/** A keyword or rules word of the card with its reminder; `text` is null for a keyword the glossary does not know. */
export interface KeywordNote {
  title: string
  text: string | null
}

/**
 * The keywords of the object and the keyword words its rules mention, each once with its reminder. One whose printed
 * line carries its own reminder is left out, as is a keyword without a reminder that the rules already name; a line
 * that is one keyword alone ("Flying") takes the reminder itself, as a card prints it, and is not listed again.
 */
export function keywordNotes(object: ObjectView, rules: Rules): KeywordNote[] {
  const texts = textsOf(rules)
  const said = texts.join('\n').toLowerCase()
  const reminded = (title: string): boolean =>
    rules.lines.some(
      (line) => line.reminder !== null && line.text.toLowerCase().includes(title.toLowerCase()),
    )
  const notes: KeywordNote[] = []
  const seen = new Set<Term>()
  const add = (term: Term): void => {
    if (seen.has(term)) return
    seen.add(term)
    if (reminded(term.title)) return
    const alone = rules.lines.find(
      (line) => line.reminder === null && line.keyword === undefined && named(term, plainLine(line.text)),
    )
    if (alone === undefined) notes.push({ title: term.title, text: term.text })
    else alone.reminder = term.text
  }
  for (const name of keywordNames(object)) {
    const term = termFor(name)
    if (term !== undefined) add(term)
    else if (!said.includes(name.toLowerCase())) notes.push({ title: name, text: null })
  }
  for (const text of texts) for (const term of mentions(text)) add(term)
  return notes
}

/** A printed number as a number; null for a star or a missing one. */
const numberOf = (text: string | null | undefined): number | null =>
  text == null || !/^-?\d+$/.test(text) ? null : Number(text)

/** The printed numbers of the face shown, as the card endpoint gives them. */
export interface PrintedNumbers {
  power: string | null
  toughness: string | null
  loyalty: string | null
  defense: string | null
}

/** One fact of a card's state as a chip of the preview. */
export interface StateFact {
  key: string
  /** The chip's words: "5/5", "+1/+1 ×3", "Tapped". */
  text: string
  /** What the number was on the printed card, when it moved: "printed 2/2". */
  was?: string
  tone: 'up' | 'down' | 'danger' | 'plain'
  /** The fact in full words for a screen reader. */
  words: string
}

const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1)

const toneOf = (pairs: readonly (readonly [number, number])[]): StateFact['tone'] => {
  const up = pairs.some(([now, was]) => now > was)
  const down = pairs.some(([now, was]) => now < was)
  return up === down ? 'plain' : up ? 'up' : 'down'
}

/** The power and toughness now, when the picture does not print them: moved from the printed ones, or not known to be printed. */
function sizeFact(object: ObjectView, printed: PrintedNumbers | null): StateFact | null {
  const { power, toughness } = object
  if (power === null || toughness === null) return null
  const text = `${power}/${toughness}`
  const was =
    object.kind === 'Token'
      ? ([object.printed_power ?? null, object.printed_toughness ?? null] as const)
      : ([numberOf(printed?.power), numberOf(printed?.toughness)] as const)
  const plain: StateFact = { key: 'pt', text, tone: 'plain', words: `Power and toughness ${text}` }
  if (was[0] === null || was[1] === null) return printed === null || object.kind === 'Token' ? plain : null
  if (was[0] === power && was[1] === toughness) return null
  return {
    ...plain,
    was: `printed ${was[0]}/${was[1]}`,
    tone: toneOf([
      [power, was[0]],
      [toughness, was[1]],
    ]),
    words: `Power and toughness ${text}, printed ${was[0]}/${was[1]}`,
  }
}

/**
 * The state of `object` that its printed card does not show, as chips in a fixed order: its size where it moved, its
 * loyalty or defense, its counters, then what it is doing (tapped, summoning sick, damage, in combat and the rest of
 * `statusWords`). `printed` holds the numbers of the face shown, or null while they are not known.
 */
export function stateFacts(
  object: ObjectView,
  printed: PrintedNumbers | null,
  role: CombatRole | null,
): StateFact[] {
  const facts: StateFact[] = []
  const size = sizeFact(object, printed)
  if (size !== null) facts.push(size)
  const stat = statCounterOf(object)
  if (stat !== null) {
    const start = numberOf(stat.kind === 'loyalty' ? printed?.loyalty : printed?.defense)
    const name = capital(stat.kind)
    facts.push({
      key: stat.kind,
      text: `${name} ${stat.count}`,
      ...(start === null || start === stat.count ? {} : { was: `starts at ${start}` }),
      tone: start === null ? 'plain' : toneOf([[stat.count, start]]),
      words: `${name} ${stat.count}`,
    })
  }
  for (const chip of counterChips(object)) {
    const text = chip.count === 1 ? chip.key : `${chip.key} ×${chip.count}`
    facts.push({
      key: `counter-${chip.key}`,
      text,
      tone: chip.tone,
      words: `${chip.count} ${chip.key} ${chip.count === 1 ? 'counter' : 'counters'}`,
    })
  }
  for (const words of statusWords(object, role)) {
    const damage = / damage/.test(words) && (object.permanent?.damage ?? 0) > 0
    facts.push({
      key: `status-${words}`,
      text: capital(words),
      tone: damage && isLethal(object) ? 'danger' : 'plain',
      words,
    })
  }
  return facts
}
