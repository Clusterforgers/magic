/** Terms typed into the card search (`t:elf c:green mv<=3`): what they ask for, in words, and what they get wrong. */
import { DECK_FORMATS, formatLabel } from '@/features/decks/format'

/** How the colours typed compare with a card's (`colors_match` of `GET /api/cards`). */
export type ColorsMatch = 'includes' | 'exactly' | 'within'

/** What a typed search asks for: the free text left over and each kind of term; an absent field was not typed. */
export interface Terms {
  text: string
  type?: string
  /** Letters of WUBRG, or `C` alone for colorless. */
  colors?: string
  colorsMatch?: ColorsMatch
  /** Letters of WUBRG, or `C` alone for colorless. */
  identity?: string
  /** `3`, `2-4` or `5+`. */
  manaValue?: string
  format?: string
  /** What the terms say, in words, in the order typed. */
  said: string[]
  /** What is wrong with a term, in words; that term is left out of the search. */
  problems: string[]
}

type Kind = 'type' | 'colors' | 'identity' | 'manaValue' | 'format' | 'text'

const KINDS: Readonly<Record<string, Kind>> = {
  t: 'type',
  type: 'type',
  c: 'colors',
  color: 'colors',
  colors: 'colors',
  colour: 'colors',
  id: 'identity',
  ci: 'identity',
  identity: 'identity',
  mv: 'manaValue',
  cmc: 'manaValue',
  cost: 'manaValue',
  manavalue: 'manaValue',
  f: 'format',
  format: 'format',
  legal: 'format',
  o: 'text',
  oracle: 'text',
  name: 'text',
}

/** Terms of other card searches that this one lacks; any other word with a colon is part of a name. */
const LACKING = new Set(
  'pow power tou toughness loy loyalty r rarity s set e edition is not kw keyword a artist m mana usd eur game year'.split(
    ' ',
  ),
)

const COLOR_WORDS: Readonly<Record<string, string>> = {
  white: 'W',
  blue: 'U',
  black: 'B',
  red: 'R',
  green: 'G',
  colorless: 'C',
  colourless: 'C',
}
const COLOR_NAMES: ReadonlyArray<[string, string]> = [
  ['W', 'white'],
  ['U', 'blue'],
  ['B', 'black'],
  ['R', 'red'],
  ['G', 'green'],
]

/** The highest mana value a search may name. */
const MOST = 99

const TERM = /^(-?)([a-z]+)(<=|>=|[:=<>])(.*)$/i

/** The words of `text`, with a quoted part kept whole and its quotes on. */
const wordsOf = (text: string): string[] => text.match(/(?:"[^"]*"?|[^\s"])+/g) ?? []

const listed = (words: readonly string[], last: string): string =>
  words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} ${last} ${words.at(-1)}`

/** The letters of `value` in WUBRG order: a colour's name, or letters such as `ug`; null when it is neither. */
function lettersOf(value: string): string | null {
  const low = value.toLowerCase()
  const letters = COLOR_WORDS[low] ?? low.toUpperCase()
  if (letters === 'C') return 'C'
  if (!/^[WUBRG]+$/.test(letters)) return null
  return COLOR_NAMES.map(([letter]) => letter)
    .filter((letter) => letters.includes(letter))
    .join('')
}

const namesOf = (letters: string, last = 'and'): string =>
  letters === 'C'
    ? 'colorless'
    : listed(
        COLOR_NAMES.filter(([letter]) => letters.includes(letter)).map(([, name]) => name),
        last,
      )

/** Whether `text` holds a term, so its words are not all looked for in names. */
export const hasTerms = (terms: Terms): boolean => terms.said.length > 0 || terms.problems.length > 0

/** The free text of `typed` replaced by `name`, its terms kept. */
export function withText(typed: string, name: string): string {
  const terms = wordsOf(typed).filter((word) => {
    const kind = KINDS[TERM.exec(word)?.[2]?.toLowerCase() ?? '']
    return kind !== undefined && kind !== 'text'
  })
  return [name, ...terms].join(' ')
}

/** Reads `typed`. A term without its value yet asks nothing, so a search does not jump while it is typed. */
export function readTerms(typed: string): Terms {
  const terms: Terms = { text: '', said: [], problems: [] }
  const text: string[] = []
  const types: string[] = []
  let low = 0
  let high = Number.POSITIVE_INFINITY
  let valued = false
  for (const word of wordsOf(typed)) {
    const match = TERM.exec(word)
    const key = match?.[2]?.toLowerCase() ?? ''
    const kind = KINDS[key]
    if (match === null || (kind === undefined && !LACKING.has(key))) {
      text.push(word)
      continue
    }
    const sign = match[3] ?? ':'
    const value = (match[4] ?? '').replaceAll('"', '').trim()
    if (value === '') continue
    if (kind === undefined) {
      terms.problems.push(`This search has no term “${key}”. It knows t, c, id, mv, f and o.`)
      continue
    }
    if (match[1] === '-') {
      terms.problems.push(`“${word}” cannot be left out: this search only narrows to what a term names.`)
      continue
    }
    if (kind === 'text') text.push(value.includes(' ') ? `"${value}"` : value)
    else if (kind === 'type') types.push(value)
    else if (kind === 'colors') {
      const letters = lettersOf(value)
      if (letters === null)
        terms.problems.push(`“${value}” is no color: use a name such as green, or letters such as ug.`)
      else {
        terms.colors = letters
        terms.colorsMatch = sign === '=' ? 'exactly' : sign === '<=' || sign === '<' ? 'within' : 'includes'
      }
    } else if (kind === 'identity') {
      const letters = lettersOf(value)
      if (letters === null)
        terms.problems.push(`“${value}” is no color: use a name such as green, or letters such as ug.`)
      else terms.identity = letters
    } else if (kind === 'format') {
      const named = value.toLowerCase()
      const near = DECK_FORMATS.filter((known) => known !== 'freeform' && known.startsWith(named))
      const format = near.includes(named) ? named : near.length === 1 ? near[0] : undefined
      if (format === undefined) terms.problems.push(`“${value}” is no format this search knows.`)
      else terms.format = format
    } else {
      const range = /^(\d{1,2})(?:-(\d{1,2})|(\+))?$/.exec(value)
      const plain = range !== null && range[2] === undefined && range[3] === undefined
      if (range === null || (!plain && sign !== ':' && sign !== '=')) {
        terms.problems.push(`“${word}” is no mana value: use mv:3, mv:2-4, mv<=3 or mv>=5.`)
        continue
      }
      const number = Number(range[1])
      const above = range[3] !== undefined || sign === '>=' || sign === '>'
      const below = sign === '<=' || sign === '<'
      if (!below) low = Math.max(low, number + (sign === '>' ? 1 : 0))
      if (!above) high = Math.min(high, Number(range[2] ?? number) - (sign === '<' ? 1 : 0))
      valued = true
    }
  }
  if (types.length > 0) {
    terms.type = types.join(' ')
    terms.said.push(`type ${terms.type}`)
  }
  if (terms.colors !== undefined) {
    const { colors, colorsMatch } = terms
    const names = namesOf(colors, colorsMatch === 'within' ? 'or' : 'and')
    terms.said.push(
      colors === 'C' || (colorsMatch === 'includes' && colors.length === 1)
        ? names
        : colorsMatch === 'includes'
          ? `both ${names}`.replace(/^both (?=.*,)/, 'all of ')
          : `only ${names}`,
    )
  }
  if (terms.identity !== undefined) {
    const { identity } = terms
    terms.said.push(
      identity === 'C' ? 'for a colorless deck' : `for a ${namesOf(identity).replaceAll(' and ', '-')} deck`,
    )
  }
  if (valued) {
    if (low > high) terms.problems.push('No card has a mana value that fits all of these.')
    else {
      terms.manaValue =
        high === Number.POSITIVE_INFINITY ? `${low}+` : low === high ? `${low}` : `${low}-${high}`
      terms.said.push(
        high === Number.POSITIVE_INFINITY
          ? `mana value ${low} or more`
          : low === high
            ? `mana value ${low}`
            : low === 0
              ? `mana value ${high} or less`
              : `mana value ${low} to ${Math.min(high, MOST)}`,
      )
    }
  }
  if (terms.format !== undefined) terms.said.push(`legal in ${formatLabel(terms.format)}`)
  terms.text = text.join(' ')
  return terms
}
