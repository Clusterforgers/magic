/** The words of the counter marks on a small card (pure): the kind in words and how many, each mark whole, and what is left out as "3 more". */
import { foldCounters } from './cardModel'
import type { CounterChip } from './cardModel'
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
}

/** The px between two marks of a row. */
const GAP_PX = 2

const countWords = (count: number, name: string): string =>
  `${count} ${name} ${count === 1 ? 'counter' : 'counters'}`

/** The fullest writing of `chip` that fits: "+1/+1 ×3", "+1×3"; "indestructible", "indest."; a kind's sign where no word fits. */
function counterText(chip: CounterChip, fits: (text: string) => boolean): string {
  const times = chip.count === 1 ? '' : `×${chip.count}`
  const power = chip.tone !== 'plain'
  const words = power ? [chip.symbol, chip.symbol.split('/')[0] ?? chip.symbol] : [chip.key]
  const written = words.flatMap((word) => (times === '' ? [word] : [`${word} ${times}`, `${word}${times}`]))
  const found = written.find(fits)
  if (found !== undefined) return found
  const short = power ? null : abbreviate(chip.key, (text) => fits(text + times))
  if (short !== null) return short + times
  const sign = chip.symbol === chip.key ? chip.key.slice(0, 3) : chip.symbol
  return sign + times
}

/** The rows that `marks` take, each filled as far as it goes. */
function rowsOf(marks: readonly CounterMark[], width: (text: string) => number, span: number): number {
  let rows = 0
  let left = 0
  for (const { text } of marks) {
    const px = width(text)
    if (rows > 0 && px + GAP_PX <= left) left -= px + GAP_PX
    else {
      rows += 1
      left = span - px
    }
  }
  return rows
}

/**
 * The marks of `chips` in `rows` rows of `span` px, all of them where they fit; else those that matter most first
 * (`foldCounters`) and a last mark that says how many kinds are left out, which never reads as a bonus to power.
 */
export function counterMarks(
  chips: readonly CounterChip[],
  { span, rows, fontPx = 11, single = false }: CounterRoom,
): CounterMark[] {
  const width = (text: string): number => markPx(text, fontPx)
  const fits = (text: string): boolean => width(text) <= span
  const mark = (chip: CounterChip): CounterMark => ({
    key: chip.key,
    text: counterText(chip, fits),
    words: countWords(chip.count, chip.key),
    tone: chip.tone,
  })
  const taken = (marks: readonly CounterMark[]): number =>
    single ? marks.length : rowsOf(marks, width, span)
  const room = Math.max(1, Math.floor(rows))
  const all = chips.map(mark)
  if (taken(all) <= room) return all
  for (let kept = chips.length - 1; kept >= 1; kept -= 1) {
    const { shown, rest } = foldCounters(chips, kept)
    const more: CounterMark = {
      key: 'more',
      text: `${rest.length} more`,
      words: rest.map((chip) => countWords(chip.count, chip.key)).join(', '),
      tone: 'plain',
      more: true,
    }
    const marks = [...shown.map(mark), more]
    if (taken(marks) <= room) return marks
  }
  // One row that holds one mark: the kind that matters most, and that it is not alone.
  const { shown, rest } = foldCounters(chips, 1)
  return shown.map((chip) => {
    const text = counterText(chip, (one) => fits(`${one} …`))
    return {
      ...mark(chip),
      text: `${text} …`,
      words: [chip, ...rest].map((one) => countWords(one.count, one.key)).join(', '),
    }
  })
}

/** The rows the marks of `chips` take when none is left out. */
export function counterRows(chips: readonly CounterChip[], span: number, fontPx = 11): number {
  const marks = counterMarks(chips, { span, rows: Number.MAX_SAFE_INTEGER, fontPx })
  return rowsOf(marks, (text) => markPx(text, fontPx), span)
}
