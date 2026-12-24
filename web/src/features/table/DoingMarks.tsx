/** The marks on a card for what resolved abilities left on it (`doing.ts`): a small icon and a few words each. */
import { Archive, Ban, ChevronsUp, Copy, Play, Tag, Timer } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { Fragment } from 'react'
import { ColorDot } from '@/components/ColorDot'
import { cn } from '@/lib/utils'
import { fitDoings } from './doing'
import { fontPx } from './GrantMarks'
import { layoutWords, markPx } from './markLayout'
import type { Doing, DoingKind } from './doing'
import { SeatDot } from './PodParts'

const ICON: Record<Exclude<DoingKind, 'owner'>, LucideIcon> = {
  restrict: Ban,
  leaves: Timer,
  playable: Play,
  holds: Archive,
  chosen: Tag,
  copy: Copy,
  grant: ChevronsUp,
}

// The tone tints the icon alone; the words on the mark say it, so the colour is never the only cue.
const TONE: Record<DoingKind, string> = {
  restrict: 'text-destructive',
  leaves: 'text-warning',
  playable: 'text-primary',
  owner: '',
  holds: 'text-muted-foreground',
  chosen: 'text-muted-foreground',
  copy: 'text-muted-foreground',
  grant: 'text-success',
}

// The px of a sign with the gap after it.
const SIGN_PX = 14
// Fewer letters than this tell no word.
const LEAST_LETTERS = 3

/** The height of a mark with the gap under it, in px. */
export const DOING_LINE_PX = 18

/** The sign before the words: the dots of a chosen color, the dot of a player, a clock for what ends soon, else the kind's icon. */
function Sign({ one }: { one: Doing }) {
  const Icon = one.soon === true ? Timer : one.kind === 'owner' ? null : ICON[one.kind]
  if (one.colors !== undefined && one.colors.length > 0)
    return one.colors.map((color) => <ColorDot key={color} color={color} className="size-3" />)
  return (
    <>
      {Icon === null ? null : (
        <Icon
          aria-hidden="true"
          className={cn('size-3 shrink-0', one.soon === true ? 'text-warning' : TONE[one.kind])}
        />
      )}
      {one.seat === undefined ? null : <SeatDot seat={one.seat} className="size-2" />}
    </>
  )
}

/** A name of one word that was cut reads as a cut ("Counter…"), never as another word ("Counters."). */
const cutName = (one: Doing, lines: string[], fits: (line: string) => boolean): string[] => {
  const [line] = lines
  if (one.title !== true || line === undefined || one.label.includes(' ') || !line.endsWith('.')) return lines
  for (let kept = line.length - 1; kept >= LEAST_LETTERS; kept -= 1) {
    const short = `${line.slice(0, kept)}…`
    if (fits(short)) return [short]
  }
  return []
}

/**
 * The words of a mark in `span` px and at most `maxLines` lines, none cut: with its sign beside them, and where that
 * would drop a word, alone (the words say what the sign does). A color or a player keeps its sign, which is the value.
 */
export function doingWords(
  one: Doing,
  span: number,
  font: number,
  maxLines: number,
): { lines: string[]; sign: boolean } {
  const value = (one.colors ?? []).length > 0 || one.seat !== undefined
  const signs = (one.colors?.length ?? 0) + (one.seat === undefined ? 0 : 1) + (one.soon === true ? 1 : 0)
  const briefs = (one.brief ?? one.label).split(', ')
  // Several restrictions are several items, so what has no room goes as a whole; a name keeps its comma.
  const items =
    one.kind === 'restrict' || one.kind === 'grant'
      ? one.label.split(', ').map((text, at) => ({ text, brief: briefs[at] ?? text }))
      : [{ text: one.label, brief: briefs.join(', ') }]
  const beside = layoutWords(items, { span: span - SIGN_PX * Math.max(1, signs), fontPx: font, maxLines })
  const full = items.map((item) => item.text).join(' ')
  // A lone word that is wider than the mark comes back whole, too: only lines that fit count.
  const fits = (line: string): boolean => markPx(line, font) <= span
  if (!beside.cut && beside.lines.join(' ') === full) return { lines: beside.lines, sign: true }
  // What a layout tells: its letters, or nothing where the first item is cut or a name's first word does not fit.
  const [head] = items
  const told = ({ lines, cut }: { lines: readonly string[]; cut: boolean }): number => {
    const text = lines.join(' ')
    if (!lines.every(fits)) return 0
    const whole = items.length > 1 && [head?.text, head?.brief].some((first) => text.startsWith(`${first}`))
    const named = one.title === true
    if (cut && !whole && !named) return 0
    const letters = text.replace(/[….\s]/g, '').length
    return letters < Math.min(LEAST_LETTERS, one.label.length) ? 0 : letters
  }
  if (value) return { lines: told(beside) === 0 ? [] : beside.lines, sign: true }
  const alone = layoutWords(items, { span, fontPx: font, maxLines })
  // A letter or two more is not worth the sign.
  if ((!alone.cut && alone.lines.join(' ') === full) || told(alone) > told(beside) + 2)
    return { lines: cutName(one, alone.lines, fits), sign: false }
  return { lines: told(beside) === 0 ? [] : cutName(one, beside.lines, fits), sign: true }
}

/** The rows that the marks of `doings` take, each of at most two lines, with none left out but those past `most`. */
export function doingRows(
  doings: readonly Doing[],
  { span, font, most }: { span: number; font: number; most: number },
): number {
  return doings
    .slice(0, most)
    .reduce((rows, one) => rows + Math.max(1, doingWords(one, span, font, 2).lines.length), 0)
}

interface DoingMarksProps {
  doings: readonly Doing[]
  /** How many lines there are for the marks. */
  lines: number
  /** The most marks, however many lines there are. */
  most?: number
  /** The width in px a mark may use, which decides the words it writes and in how many lines. */
  span: number
  /** The text size class of the face. */
  text: string
}

/** The marks that fit, the most important first; the last one counts what is left out ("+2"). */
export function DoingMarks({ doings, lines, most = 2, span, text }: DoingMarksProps) {
  const { shown, rest } = fitDoings(doings, Math.min(lines, most))
  // A second line goes to the first mark that needs one, as long as every mark keeps its own.
  let spare = lines - shown.length
  const font = fontPx(text)
  return shown.map((one, at) => {
    const last = at === shown.length - 1 && rest.length > 0
    const words = doingWords(one, last ? span - SIGN_PX : span, font, spare > 0 ? 2 : 1)
    spare -= words.lines.length - 1
    return (
      <span
        key={one.key}
        data-slot="card-doing"
        data-kind={one.kind}
        title={one.words}
        className={cn(
          'flex h-fit max-w-full min-w-0 shrink-0 items-center gap-0.5 rounded-sm bg-background px-1 font-semibold whitespace-nowrap text-foreground shadow-sm ring-1 ring-border-strong',
          text,
          words.lines.length > 1 ? 'leading-3.5' : 'leading-4',
        )}
      >
        {words.sign ? <Sign one={one} /> : null}
        <span className="min-w-0">
          {words.lines.length === 0 ? <span className="sr-only">{one.label}</span> : null}
          {words.lines.map((line, index) => (
            <Fragment key={line}>
              {index === 0 ? null : ' '}
              <span className="block truncate">{line}</span>
            </Fragment>
          ))}
        </span>
        {last ? (
          <span
            data-slot="card-doing-more"
            title={rest.map((other) => other.words).join('\n')}
            className="shrink-0 ps-0.5 text-muted-foreground"
          >
            +{rest.length}
          </span>
        ) : null}
      </span>
    )
  })
}
