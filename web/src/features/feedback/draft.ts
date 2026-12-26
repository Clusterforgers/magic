/** The unsent feedback of an account, kept in this browser so closing the window or reloading loses nothing. */
import { CHOICES, MAX_CHARS, cutTo } from './words'
import type { Choice } from './words'
import { isRecord, isText } from '@/net/check'

/** The card of an unsent card report. */
export interface DraftCard {
  oracleId: string
  name: string
}

/** What is written so far. */
export interface Draft {
  /** The choice, or none yet. */
  choice: Choice | null
  first: string
  second: string
  /** The card chosen for a card report. */
  card: DraftCard | null
  /** What the card does wrong. */
  note: string
}

/** Nothing written. */
export const EMPTY_DRAFT: Draft = { choice: null, first: '', second: '', card: null, note: '' }

/** The most characters of a card's note (`MAX_FIX_NOTE_CHARS` of `mtg_protocol::rest`). */
export const MAX_NOTE_CHARS = 280

const keyOf = (account: string): string => `magic.feedback.${account}`

const text = (value: unknown, most: number): string => (isText(value) ? cutTo(value, most) : '')

/** The draft of an account; an unreadable one is empty. */
export function readDraft(account: string): Draft {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(keyOf(account)) ?? 'null')
    if (!isRecord(kept)) return EMPTY_DRAFT
    const card = kept.card
    return {
      choice: CHOICES.find((choice) => choice === kept.choice) ?? null,
      first: text(kept.first, MAX_CHARS),
      second: text(kept.second, MAX_CHARS),
      card:
        isRecord(card) && isText(card.oracleId) && isText(card.name)
          ? { oracleId: card.oracleId, name: card.name }
          : null,
      note: text(kept.note, MAX_NOTE_CHARS),
    }
  } catch {
    return EMPTY_DRAFT
  }
}

/** Whether a draft holds anything a writer would miss. */
export const holdsWords = (draft: Draft): boolean =>
  draft.first.trim() !== '' || draft.second.trim() !== '' || draft.note.trim() !== '' || draft.card !== null

/** Keeps the draft of an account; one without words is forgotten. */
export function keepDraft(account: string, draft: Draft): void {
  try {
    if (holdsWords(draft)) localStorage.setItem(keyOf(account), JSON.stringify(draft))
    else localStorage.removeItem(keyOf(account))
  } catch {
    // A browser that keeps nothing still sends.
  }
}
