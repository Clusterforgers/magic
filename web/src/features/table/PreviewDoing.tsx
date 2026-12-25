import type { ObjectView } from '@/protocol/generated'
import { counterChips, counterWords } from './cardModel'
import { isUnattached } from '@/play/hosts'
import { RulesText } from './RulesText'
import { heldByAttachments } from './doing'
import type { Doing } from './doing'

/** From this many kinds of counters the card may count some instead of naming them (`foldCounters`). */
const MANY_KINDS = 2

/** Whether a tile of the preview (`holds.ts`) says it: a card it holds, copies or chose, and what an attachment forbids. */
const onTiles = (object: ObjectView, { kind, key }: Doing): boolean =>
  kind === 'holds' ||
  kind === 'copy' ||
  key.startsWith('chosen:#') ||
  (kind === 'restrict' && heldByAttachments(object))

/**
 * The preview's lines for the marks on the card, one sentence each: what resolved abilities left on it, and every
 * counter where the card may have no room for them (pure).
 */
export function doingLines(object: ObjectView, doings: readonly Doing[]): string[] {
  const lines = doings.filter((one) => !onTiles(object, one)).map((one) => `${one.words}.`)
  if (object.face_down === true && object.name !== '')
    lines.push('It lies face down: the others do not see which card it is.')
  if (isUnattached(object)) lines.push('Not attached to anything.')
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
        <li key={line}>
          <RulesText text={line} />
        </li>
      ))}
    </ul>
  )
}
