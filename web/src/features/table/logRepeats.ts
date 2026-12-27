/** What the log says over and over, said once with its number: fifteen equal triggers that resolve one after the other. */
import type { FoldedLine } from './logFold'

/** How many times something is said before the log counts it instead. */
const TIMES_FROM = 3
/** How many times one line is said before the log counts it. */
const LINE_FROM = 2
/** The most lines that are read as one thing said again: a round of passes, a resolution and what it did. */
const LINES_MOST = 8

const same = (one: FoldedLine | undefined, other: FoldedLine | undefined): boolean =>
  one !== undefined &&
  other !== undefined &&
  one.kind === 'play' &&
  other.kind === 'play' &&
  one.manual === undefined &&
  other.manual === undefined &&
  one.text === other.text &&
  one.minor === other.minor &&
  one.passed.join() === other.passed.join()

/** How many times the `period` lines from `from` on stand there one after the other. */
function timesFrom(lines: readonly FoldedLine[], from: number, period: number): number {
  let at = from + period
  while (same(lines[at - period], lines[at])) at += 1
  return Math.floor((at - from) / period)
}

/** `text` with how often it happened: in the words of the number where the line counts one thing. */
export function counted(text: string, times: number): string {
  const drawn = /^(.+ draws?) a card$/u.exec(text)
  if (drawn !== null) return `${drawn[1]} ${times} cards`
  const made = /^(.+? creates?) an? (.+) token$/u.exec(text)
  if (made !== null) return `${made[1]} ${times} ${made[2]} tokens`
  return times === 2 ? `${text} (twice)` : `${text} (${times} times)`
}

/**
 * `lines` with every run of equal lines, or of equal groups of lines, drawn once: what it tells carries the number, and
 * the quiet lines around it (the passes, the start and the end of a resolution) stand once beside it.
 */
export function foldRepeats(lines: readonly FoldedLine[]): FoldedLine[] {
  const folded: FoldedLine[] = []
  let at = 0
  while (at < lines.length) {
    let best = { period: 1, times: 1 }
    for (let period = 1; period <= LINES_MOST; period += 1) {
      const least = period === 1 ? LINE_FROM : TIMES_FROM
      if (at + period * least > lines.length) break
      const times = timesFrom(lines, at, period)
      if (times >= least && times * period > best.times * best.period) best = { period, times }
    }
    const { period, times } = best
    const group = lines.slice(at, at + period)
    const told = group.some((line) => !line.minor)
    for (const line of group)
      folded.push(
        times === 1 || line.passed.length > 0 || (told && line.minor)
          ? line
          : { ...line, text: counted(line.text, times) },
      )
    at += period * times
  }
  return folded
}
