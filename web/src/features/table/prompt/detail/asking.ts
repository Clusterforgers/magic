import { isValidElement, type ReactNode } from 'react'
/**
 * What asks the pending decision and where its detail is drawn: the card of the band's chip, the rules text with the
 * asked clause, the run of triggers it is one of, and whether the decision brings the Stack column forward.
 */
import type { PendingDecision } from '@/play/store'
import type { AskingCause, CardIdentity, DecisionKind, ObjectId, RunView } from '@/protocol/generated'

/** The decisions answered on the board, in the hand or in the band alone: the Stack column stays as the viewer left it. */
const NO_DETAIL: ReadonlySet<string> = new Set([
  'Priority',
  'Mulligan',
  'BottomCards',
  'DeclareAttackers',
  'DeclareBlockers',
  'Discard',
])

/** The name of a decision's kind: the key it came with. */
export function kindKey(kind: DecisionKind): string {
  return typeof kind === 'object' && kind !== null ? (Object.keys(kind)[0] ?? '') : ''
}

/** Whether a decision of the kind `name` has detail for the Stack column or the decision sheet. */
export function detailKind(name: string): boolean {
  return name !== '' && !NO_DETAIL.has(name)
}

/** The sheet's one line: who asks, the place in a run, or the decision's name. */
export function sheetTitle(asker: (Asker & { shown: string }) | null, label: string, paying = false): string {
  if (asker === null || asker.shown === '') return label
  if (paying) return `Pay for ${asker.shown}`
  if (asker.run !== undefined) {
    return `${asker.cause?.name ?? asker.shown} · ${asker.run.index} of ${asker.run.entries.length}`
  }
  return `${asker.shown} asks you`
}

/** Whether `pending` has detail for the Stack column or the decision sheet: every decision but those of `NO_DETAIL`. */
export function hasDetail(pending: PendingDecision | null): boolean {
  return pending !== null && !NO_DETAIL.has(kindKey(pending.decision.kind))
}

/** The object a decision names as what asks: its `source`, or the spell of a payment. */
export function namedSource(kind: DecisionKind): ObjectId | undefined {
  const options: unknown = typeof kind === 'object' && kind !== null ? Object.values(kind)[0] : undefined
  if (typeof options !== 'object' || options === null) return undefined
  const { source, spell } = options as { source?: unknown; spell?: unknown }
  if (typeof source === 'number') return source
  return typeof spell === 'number' ? spell : undefined
}

/** What asks a decision, for the band's chip and the column's entry. */
export interface Asker {
  /** The card to draw and to light on the board, while the view may hold it. */
  source: ObjectId | undefined
  /** The spell or ability on the stack that asks. */
  stack: ObjectId | undefined
  /** It is resolving now; false while it is being cast or put on the stack. */
  resolving: boolean
  /** The source's name as the server gave it; empty when it gave none. */
  name: string
  /** The printed card the source last was, for its picture once it has left its zone. */
  identity?: CardIdentity | undefined
  /** The asking ability's rules text. */
  text: string | undefined
  /** The asked clause of `text`, in UTF-16 code units. */
  clause: readonly [number, number] | undefined
  /** The clauses of `text` asked with it in one question: the other kinds of target. */
  also?: readonly (readonly [number, number])[]
  /** What triggered the asking ability. */
  cause: AskingCause | undefined
  /** The run of triggers it is one of. */
  run: RunView | undefined
  /** The question is not in the source's words (a rule of the game, another object's effect): nothing is marked. */
  foreign?: boolean
}

/**
 * What asks `pending`: the server's `asking`, else (a fixture, an older server) the object the decision names. Null for
 * a decision nothing asks.
 */
export function askerOf(pending: PendingDecision | null): Asker | null {
  if (pending === null || !hasDetail(pending)) return null
  const { asking } = pending
  const named = namedSource(pending.decision.kind)
  if (asking === undefined) {
    if (named === undefined) return null
    return {
      source: named,
      stack: undefined,
      resolving: false,
      name: '',
      identity: undefined,
      text: undefined,
      clause: undefined,
      cause: undefined,
      run: undefined,
    }
  }
  return {
    source: asking.source,
    stack: asking.stack,
    resolving: asking.resolving === true,
    name: asking.name ?? '',
    identity: asking.identity,
    text: asking.text,
    clause: asking.clause,
    cause: asking.cause,
    run: asking.run,
    ...(asking.foreign === true ? { foreign: true } : {}),
    ...(asking.later === undefined
      ? {}
      : { also: asking.later.flatMap((one) => (one.clause === undefined ? [] : [one.clause])) }),
  }
}

/** `text` in pieces, those of `clauses` marked, in the order of the text; a clause that does not fit it marks nothing. */
export function markedPieces(
  text: string,
  clauses: readonly (readonly [number, number])[],
): { text: string; marked: boolean }[] {
  const pieces: { text: string; marked: boolean }[] = []
  let at = 0
  for (const [start, end] of [...clauses].sort((a, b) => a[0] - b[0])) {
    if (start < at || end <= start || end > text.length) continue
    pieces.push(
      { text: text.slice(at, start), marked: false },
      { text: text.slice(start, end), marked: true },
    )
    at = end
  }
  pieces.push({ text: text.slice(at), marked: false })
  return pieces.filter((piece) => piece.text !== '')
}

/** `text` in three pieces around `clause`; the whole text first when there is no clause or it does not fit the text. */
export function clauseParts(
  text: string,
  clause: readonly [number, number] | undefined,
): { before: string; marked: string; after: string } {
  if (clause === undefined) return { before: text, marked: '', after: '' }
  const [start, end] = clause
  if (!(start >= 0 && end > start && end <= text.length)) return { before: text, marked: '', after: '' }
  return { before: text.slice(0, start), marked: text.slice(start, end), after: text.slice(end) }
}

/** The words of `text` that `clause` marks; null when there is no clause or it does not fit the text. */
export function askedWords(text: string, clause: readonly [number, number] | undefined): string | null {
  const { marked } = clauseParts(text, clause)
  return marked.trim() === '' ? null : marked.trim()
}

const plain = (words: string): string =>
  words
    .toLowerCase()
    .replace(/^you may /u, '')
    .replace(/[^\p{L}\p{N}{}+/-]+/gu, ' ')
    .trim()

/** The words a reader sees in `text`: those of its parts, without what only a screen reader is told. */
export function seenWords(text: ReactNode): string {
  if (typeof text === 'string' || typeof text === 'number') return String(text)
  if (Array.isArray(text)) return text.map(seenWords).join('')
  if (!isValidElement<{ children?: ReactNode; className?: string }>(text)) return ''
  return text.props.className === 'sr-only' ? '' : seenWords(text.props.children)
}

/** Whether `question` says every word of the clause `words`, so quoting it adds nothing. */
export function saysAll(question: string, words: string): boolean {
  return ` ${plain(question)} `.includes(` ${plain(words)} `)
}

const FOLLOW_UPS = [
  'If you do,',
  "If you don't,",
  "If you can't,",
  'When you do,',
  'If they do,',
  "If they don't,",
]

const sentenceEnd = (text: string, from: number): number => {
  const at = text.indexOf('. ', from)
  return at < 0 ? text.length : at + 1
}

/** Whether `at` lies inside parentheses of `text`: reminder text, which no question asks about. */
const inReminder = (text: string, at: number): boolean =>
  text.lastIndexOf('(', at) > text.lastIndexOf(')', at)

/** The starts of `words` in `lower` outside reminder text. */
const startsOf = (lower: string, words: string): number[] => {
  const found: number[] = []
  for (let at = lower.indexOf(words); at >= 0; at = lower.indexOf(words, at + 1)) {
    if (!inReminder(lower, at)) found.push(at)
  }
  return found
}

/**
 * The "you may" clause of a card's own text that `question` asks about ("Pay {1}?"), with the sentences that depend on
 * it: for a spell, whose text the server does not send. The same rule as the server's for an ability, except that the
 * card's text holds all its abilities and reminder text: a question whose words are not found marks the card's one
 * "you may", and nothing when it has more than one.
 */
export function mayClause(text: string, question: string): readonly [number, number] | undefined {
  const lower = text.toLowerCase()
  const stem = question.trim().replace(/\?+$/, '').toLowerCase()
  const may = 'you may '
  let start = stem === '' ? -1 : (startsOf(lower, stem)[0] ?? -1)
  if (start >= 0 && lower.slice(0, start).endsWith(may)) start -= may.length
  if (start < 0) {
    const mays = startsOf(lower, may)
    if (mays.length !== 1) return undefined
    start = mays[0] ?? -1
  }
  if (start < 0) return undefined
  let end = sentenceEnd(text, start)
  for (;;) {
    const rest = text.slice(end).trimStart()
    if (!FOLLOW_UPS.some((lead) => rest.startsWith(lead))) break
    end = sentenceEnd(text, text.length - rest.length)
  }
  return [start, end]
}

/**
 * The words to show for `asker` and the clause to mark: the server's, else the card's own text `own` with the "you may"
 * that `question` (a yes-or-no question's words; null for any other decision) asks about. A question that is not in
 * the source's words (`foreign`) marks nothing.
 */
export function shownWords(
  asker: Pick<Asker, 'text' | 'clause' | 'foreign'>,
  own: string | null,
  question: string | null,
): { text: string; clause: readonly [number, number] | undefined } | null {
  if (asker.text !== undefined)
    return { text: asker.text, clause: asker.foreign === true ? undefined : asker.clause }
  if (own === null) return null
  const marks = question !== null && asker.foreign !== true
  return { text: own, clause: marks ? mayClause(own, question) : undefined }
}

/** "trigger 2 of 3" for a run. */
export function runPlace(run: RunView): string {
  return `trigger ${run.index} of ${run.entries.length}`
}

/** The kicker over the column's entry: "Resolving now · asks you", or the cause and the place in its run. */
export function askKicker(asker: Asker): { lead: string; rest: string } {
  if (asker.run !== undefined) {
    return { lead: asker.cause === undefined ? 'Your triggers' : asker.cause.name, rest: runPlace(asker.run) }
  }
  if (asker.resolving) return { lead: 'Resolving now', rest: 'asks you' }
  return asker.stack === undefined
    ? { lead: 'Asks you', rest: '' }
    : { lead: 'Going on the stack', rest: 'asks you' }
}

/** What a run's row says under its name: a done one its outcome, a waiting one its effect. */
export function runRowWords(
  entry: RunView['entries'][number],
  place: number,
  index: number,
  outcome: string | undefined,
): string {
  if (entry.done === true || place < index - 1) return outcome ?? 'Done'
  const lead = place === index ? 'Next' : 'Then'
  return entry.text === undefined ? lead : `${lead} · ${entry.text}`
}
