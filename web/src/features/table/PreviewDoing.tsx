import type { ObjectView } from '@/protocol/generated'
import { counterChips, counterWords } from './cardModel'
import type { Doing } from './doing'

/** From this many kinds of counters the card may count some instead of naming them (`foldCounters`). */
const MANY_KINDS = 2

/**
 * The preview's lines for the marks on the card, one sentence each: what resolved abilities left on it, and every
 * counter where the card may have no room for them (pure).
 */
export function doingLines(object: ObjectView, doings: readonly Doing[]): string[] {
  const lines = doings.map((one) => `${one.words}.`)
  if (counterChips(object).length >= MANY_KINDS) lines.push(`${counterWords(object).join(', ')}.`)
  return lines
}

/** Those lines in a box; nothing for a card without any. */
export function PreviewDoing({ lines }: { lines: readonly string[] }) {
  if (lines.length === 0) return null
  return (
    <ul
      aria-label="Right now"
      data-slot="preview-doing"
      className="grid gap-1 rounded-md bg-muted px-2.5 py-2 leading-snug select-text"
    >
      {lines.map((line) => (
        <li key={line}>{line}</li>
      ))}
    </ul>
  )
}
