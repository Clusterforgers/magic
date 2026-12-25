/** The words of the counter marks on a card (pure): the kind in words and how many, each mark whole, and what is left out as "3 more". */
import { foldCounters } from './cardModel'
import type { CounterChip } from './cardModel'
import { flowOf, MARK_GAP_PX, rowsOf } from './faceRoom'
import type { MarkBox } from './faceRoom'
import { abbreviate, markPx } from './markLayout'

/** One mark: a kind of counter with how many, or how many kinds are left out. */
export interface CounterMark {
  key: string
  text: string
  /** The whole words, for the tooltip and a screen reader. */
  words: string
  tone: CounterChip['tone']
  /** It counts the kinds left out. */
  more?: boolean
  /** Its words have no room, so it is a sign ("+3"). */
  sign?: boolean
}

/** The room of the marks. */
export interface CounterRoom {
  /** The width of a row in px. */
  span: number
  /** How many rows there are. */
  rows: number
  /** The text size in px. */
  fontPx?: number
  /** Each mark has a row of its own. */
  single?: boolean
  /** The marks that stand before them in the same rows. */
  before?: readonly MarkBox[]
}

const countWords = (count: number, name: string): string =>
  `${count} ${name} ${count === 1 ? 'counter' : 'counters'}`

/**
 * The writings of a kind, the fullest first, each telling it: "+1/+1 ×3", "+1×3"; "indestructible", "indestruct.",
 * "indest.".
 */
function writingsOf(chip: CounterChip): string[] {
  const times = chip.count === 1 ? '' : `×${chip.count}`
  const power = chip.tone !== 'plain'
  const words = power ? [chip.symbol, chip.symbol.split('/')[0] ?? chip.symbol] : [chip.key]
  const all = words.flatMap((word) => (times === '' ? [word] : [`${word} ${times}`, `${word}${times}`]))
  for (let last = chip.key; !power;) {
    const short = abbreviate(chip.key, (text) => text.length < last.length)
    if (short === null) break
    all.push(short + times)
    last = short
  }
  return all
}

/**
 * The mark of a kind where no writing of it has room: what the counters give ("+3" for three +1/+1 counters, the same
 * number as in the stat box), the kind's symbol, or its first letters.
 */
function signOf(chip: CounterChip): string {
  if (chip.tone !== 'plain') return `${chip.symbol.charAt(0)}${chip.count}`
  const sign = chip.symbol === chip.key ? chip.key.slice(0, 3) : chip.symbol
  return chip.count === 1 ? sign : `${sign}×${chip.count}`
}

/** The marks as boxes of their rows. */
export function counterBoxes(marks: readonly CounterMark[], fontPx = 11): MarkBox[] {
  return marks.map(({ text }) => ({ px: markPx(text, fontPx) }))
}

/**
 * The marks of `chips` in `rows` rows of `span` px: all of them where they fit, in the fullest words that leave each its
 * place; else those that matter most first (`foldCounters`) and a last mark that says how many kinds are left out, which
 * never reads as a bonus to power.
 */
export function counterMarks(
  chips: readonly CounterChip[],
  { span, rows, fontPx = 11, single = false, before = [] }: CounterRoom,
): CounterMark[] {
  const room = Math.max(1, Math.floor(rows))
  const width = (text: string): number => markPx(text, fontPx)
  const mark = (chip: CounterChip, text: string): CounterMark => ({
    key: chip.key,
    text,
    words: countWords(chip.count, chip.key),
    tone: chip.tone,
  })
  const fits = (marks: readonly CounterMark[]): boolean =>
    (single ? before.length + marks.length : rowsOf([...before, ...counterBoxes(marks, fontPx)], span)) <=
    room
  for (let kept = chips.length; kept >= 1; kept -= 1) {
    const { shown, rest } = foldCounters(chips, kept)
    const more: CounterMark[] =
      rest.length === 0
        ? []
        : [
            {
              key: 'more',
              text: `${rest.length} more`,
              words: rest.map((chip) => countWords(chip.count, chip.key)).join(', '),
              tone: 'plain',
              more: true,
            },
          ]
    const writings = shown.map((chip) => {
      const found = writingsOf(chip).filter((text) => width(text) <= span)
      return found.length === 0 ? [signOf(chip)] : found
    })
    for (;;) {
      const marks = [...shown.map((chip, at) => mark(chip, writings[at]?.[0] ?? signOf(chip))), ...more]
      if (fits(marks)) return marks
      // The widest mark that can be written shorter is, whole words before an abbreviation.
      const cuts = (texts: readonly string[]): number => (texts[1]?.includes('.') === true ? 1 : 0)
      const longest = writings
        .filter((texts) => texts.length > 1)
        .sort((a, b) => cuts(a) - cuts(b) || width(b[0] ?? '') - width(a[0] ?? ''))[0]
      if (longest === undefined) break
      longest.shift()
    }
  }
  // One place for all of them: the kind that matters most, and that it is not alone.
  const left = before.length === 0 || single ? span : flowOf(before, span).left - MARK_GAP_PX
  const { shown, rest } = foldCounters(chips, 1)
  return shown.map((chip) => {
    const alone = rest.length === 0
    const texts = alone
      ? [...writingsOf(chip), signOf(chip)]
      : [...writingsOf(chip), signOf(chip), chip.key].map((text) => `${text} …`)
    const shortest = [...texts].sort((a, b) => width(a) - width(b))[0] ?? ''
    const text = texts.find((one) => width(one) <= left) ?? shortest
    return {
      ...mark(chip, text),
      sign: text.startsWith(signOf(chip)) && !writingsOf(chip).some((one) => text.startsWith(one)),
      words: [chip, ...rest].map((one) => countWords(one.count, one.key)).join(', '),
    }
  })
}
