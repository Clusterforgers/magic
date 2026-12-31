/** The words and rules of the review screen, pure (docs/web.md, Reviewing cards). */
import type { ReadCard, ReadQueueCard, ReadRow, ReadState, ReadVerdict } from '@/protocol/generated'
import { BY_HAND_TITLE } from '@/lib/byHand'
import { TO_READ } from '@/lib/toRead'
import type { ReviewTarget } from '@/lib/toRead'

/** How long a card is shown before a verdict can be given, so nobody judges a card without reading it. */
export const READ_DELAY_MS = 2000

/** The longest note of a `wrong` verdict, in characters: the server's and the fix marks' limit. */
export const MAX_READ_NOTE_CHARS = 280

/** How a row of the sheet stands, in one word the page styles by. */
export type RowTone = 'written' | 'unwritten' | 'differs' | 'by_hand' | 'no_clause'

/** The tone of a row. */
export function toneOf(row: ReadRow): RowTone {
  const state = row.state
  if (typeof state === 'string') return state
  if ('differs' in state) return 'differs'
  if ('unwritten' in state) return 'unwritten'
  return 'by_hand'
}

/** What the row's tone says, beside the engine's reading. */
export const TONE_WORDS: Readonly<Record<RowTone, string>> = {
  written: 'Reads back as printed',
  unwritten: 'Not checked yet: read the steps',
  differs: 'Worded differently: compare closely',
  by_hand: BY_HAND_TITLE,
  no_clause: 'Not on the printed card',
}

/** The engine's own English for a row, the card called by its name: its writer's wording, else the one it differs with. */
export function engineWords(row: ReadRow, name: string): string | null {
  const state = row.state
  const written = typeof state !== 'string' && 'differs' in state ? state.differs.written : null
  return (row.wording ?? written)?.replaceAll('~', () => name) ?? null
}

/** Why a by-hand row is played by hand, when the rules say so. */
export function byHandReason(row: ReadRow): string | null {
  const state = row.state
  return typeof state !== 'string' && 'by_hand' in state ? state.by_hand.reason : null
}

/**
 * Where a fault would be, over the sheet: the clauses worded otherwise and the ones nothing compared, or null when every
 * clause reads back as printed. A clause read together with the one above is not counted again.
 */
export function lookLine(card: ReadCard): string | null {
  const count = (tone: RowTone): number =>
    card.sheet.rows.filter((row) => !row.continues && toneOf(row) === tone).length
  const [differs, unwritten] = [count('differs'), count('unwritten')]
  const clauses = (number: number): string => (number === 1 ? '1 part is' : `${number} parts are`)
  const parts: string[] = []
  if (differs > 0) parts.push(`${clauses(differs)} worded differently by the game`)
  if (unwritten > 0) parts.push(`${clauses(unwritten)} not checked yet`)
  if (parts.length === 0) return null
  // Other words may be the fault itself, so only a missing check is played down.
  return `Read closely: ${parts.join(', ')}.${differs > 0 ? '' : ' That alone is no fault.'}`
}

/** The words of a draft's state. */
export const STATE_WORDS: Readonly<Record<ReadState, string>> = {
  pending: 'Unverified, waiting for a read',
  approved: 'Read, runs automatically',
  wrong: 'Found wrong',
}

/** "Found correct by 2 players", "Found wrong once": the counts on the draft's hash, or null when none. */
export function countsLine(card: Pick<ReadCard, 'correct' | 'wrong' | 'forge'>): string | null {
  const parts: string[] = []
  const players = (count: number): string => (count === 1 ? '1 player' : `${count} players`)
  if (card.correct > 0) parts.push(`found correct by ${players(card.correct)}`)
  if (card.wrong > 0) parts.push(`found wrong ${card.wrong === 1 ? 'once' : `${card.wrong} times`}`)
  if (parts.length === 0) return card.forge ? 'Translated from Forge; nobody has read it yet' : null
  const line = parts.join(', ')
  return line.charAt(0).toUpperCase() + line.slice(1)
}

/** What is wrong with a note of a `wrong` verdict, or null when it can be sent. */
export function noteProblem(note: string): string | null {
  const trimmed = note.trim()
  if (trimmed === '') return 'Say what the rules do wrong.'
  if (Array.from(trimmed).length > MAX_READ_NOTE_CHARS)
    return `Keep the note to ${MAX_READ_NOTE_CHARS} characters.`
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u0009\u000b-\u001f\u007f]/.test(trimmed)) return 'Remove the tab or control character.'
  return null
}

/** The address parameters of `/review`; none is the account's share of the week. */
export interface ReadSearch {
  /** A stored deck of the account. */
  deck?: string
  /** A precon by code. */
  precon?: string
  /** The cards of the account's own decks. */
  mine?: true
  /** Every card waiting for a first read. */
  all?: true
}

/** The address parameters of `/review`, read leniently: a deck id, a precon code, `mine=true` or `all=true`, in that order. */
export function parseReadSearch(search: Record<string, unknown>): ReadSearch {
  const text = (value: unknown): string | undefined =>
    typeof value === 'string' && value.trim() !== '' ? value.trim() : undefined
  const deck = text(search.deck)
  const precon = deck === undefined ? text(search.precon) : undefined
  // The router reads `?mine=true` as a boolean; a hand-typed `?mine=1` is a number.
  const flag = (value: unknown): boolean => value === true || value === 'true' || value === 1 || value === '1'
  const mine = deck === undefined && precon === undefined && flag(search.mine) ? true : undefined
  const all = deck === undefined && precon === undefined && !mine && flag(search.all) ? true : undefined
  return { deck, precon, mine, all }
}

/** The cards the review screen reads from its address, or null for every card waiting for a first read. */
export function targetOf(search: ReadSearch): ReviewTarget | null {
  if (search.deck !== undefined) return { deck: search.deck }
  if (search.precon !== undefined) return { precon: search.precon }
  if (search.mine === true) return { mine: true }
  return search.all === true ? null : { share: true }
}

/** What the review screen says of its queue: the heading, the line when nothing waits and the empty state's words. */
export function queueWords(
  target: ReviewTarget | null,
  title: string,
): { heading: string; nothing: string; empty: string } {
  if (target === null)
    return {
      heading: 'Review every card',
      nothing: 'Nothing waits for a first read.',
      empty: 'Every draft has a read.',
    }
  if ('share' in target)
    return {
      heading: 'Your cards this week',
      nothing: 'No card waits for a reader.',
      empty: 'Every card the game plays by a draft has a read.',
    }
  if ('mine' in target)
    return {
      heading: 'Review cards',
      nothing: 'Nothing in your decks waits for a read or a check.',
      empty: 'Every draft in your decks has a read, and the game runs every other card whole.',
    }
  return {
    heading: `Review ${title}`,
    nothing: 'Nothing in this deck waits for your read or a check.',
    empty: 'Every draft in this deck has your read, and the game runs every other card whole.',
  }
}

/** Whether every card of the queue is in the account's decks, so "in your decks" says nothing. */
export function allInDecks(target: ReviewTarget | null): boolean {
  return target !== null && ('deck' in target || 'mine' in target)
}

/** The card after `current` in the list that the reader has not judged yet, wrapping around; null when none is left. */
export function nextToRead(
  cards: readonly ReadQueueCard[],
  done: ReadonlySet<string>,
  current: string | null,
): string | null {
  const start = current === null ? -1 : cards.findIndex((card) => card.oracle_id === current)
  for (let step = 1; step <= cards.length; step += 1) {
    const card = cards[(start + step + cards.length) % cards.length]
    if (card !== undefined && !done.has(card.oracle_id)) return card.oracle_id
  }
  return null
}

/** What the reader says of a card: a verdict, or `unsure`, which leaves it to another reader. */
export type Answer = ReadVerdict | 'unsure'

/** Whether a key press stands for an answer: C, W or N outside a text field, with no modifier. */
export function verdictKey(
  event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey' | 'target'>,
): Answer | null {
  if (event.ctrlKey || event.metaKey || event.altKey) return null
  const target = event.target
  if (
    target instanceof HTMLElement &&
    (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName))
  )
    return null
  const key = event.key.toLowerCase()
  if (key === 'c') return 'correct'
  if (key === 'w') return 'wrong'
  if (key === 'n') return 'unsure'
  return null
}

/** The name a queue is kept under: `all`, `share`, `mine`, `deck:<id>` or `precon:<code>`. */
export function queueKey(target: ReviewTarget | null): string {
  if (target === null) return 'all'
  if ('share' in target) return 'share'
  if ('mine' in target) return 'mine'
  return 'deck' in target ? `deck:${target.deck}` : `precon:${target.precon}`
}

/**
 * "312 to read, 41 of them in your decks.": what is left of a queue, and how many of those the account's decks hold.
 * The second part is left out for a stored deck and the account's decks (all of it is in a deck) and when none is.
 */
export function countLine(
  cards: readonly ReadQueueCard[],
  done: ReadonlySet<string>,
  target: ReviewTarget | null,
): string {
  const left = cards.filter((card) => !done.has(card.oracle_id))
  const mine = left.filter((card) => card.in_decks).length
  const own = allInDecks(target)
  return own || mine === 0
    ? `${left.length} ${TO_READ}.`
    : `${left.length} ${TO_READ}, ${mine} of them in your decks.`
}

/** "#1,204": a card's popularity rank, or null for a card without one. */
export function rankText(rank: number | null): string | null {
  return rank === null ? null : `#${rank.toLocaleString('en-US')}`
}

const POSITION_KEY = 'mtg.read-position:'

/** The card the reader was on in this queue, as the browser kept it; null when none is kept or storage is off. */
export function savedPosition(key: string): string | null {
  try {
    return window.localStorage.getItem(POSITION_KEY + key)
  } catch {
    return null
  }
}

/** Keeps the card the reader is on, so a reload opens the queue there. */
export function savePosition(key: string, oracleId: string): void {
  try {
    window.localStorage.setItem(POSITION_KEY + key, oracleId)
  } catch {
    // Without storage a reload starts at the first card left, which is the next one to read anyway.
  }
}
