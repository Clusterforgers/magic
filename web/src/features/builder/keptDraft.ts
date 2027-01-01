/** The unsaved changes of a deck, kept in this browser until they are saved or dropped, so leaving or reloading loses nothing. */
import { isCount, isFlag, isRecord, isText } from '@/net/check'
import { isZone, readCardHit } from '@/net/decks'
import type { Draft, Line } from './deckEdit'

const PREFIX = 'magic.deckDraft.'
/** How many decks keep unsaved changes at once; the one changed longest ago goes first. */
export const KEPT_DRAFTS = 10

const keyOf = (deckId: string): string => `${PREFIX}${deckId}`

function readLine(value: unknown): Line | null {
  if (!isRecord(value) || !isZone(value.zone) || !isCount(value.count) || value.count === 0) return null
  const card = readCardHit(value.card)
  if (card === null || !(value.printingId === null || isText(value.printingId))) return null
  return {
    zone: value.zone,
    card,
    count: value.count,
    printingId: value.printingId,
    ...(isFlag(value.byHand) && value.byHand ? { byHand: true } : {}),
  }
}

/** The unsaved changes of a deck, or null for none; one that cannot be read is none. */
export function readKept(deckId: string): Draft | null {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(keyOf(deckId)) ?? 'null')
    if (!isRecord(kept) || !isText(kept.name) || !isText(kept.format) || !isText(kept.notes)) return null
    if (!Array.isArray(kept.lines)) return null
    const lines = kept.lines.map(readLine)
    // A line that cannot be read would leave the deck without a word, so the saved deck stands instead.
    if (!lines.every((line) => line !== null)) return null
    return { name: kept.name, format: kept.format, notes: kept.notes, lines }
  } catch {
    return null
  }
}

/** The decks with unsaved changes in this browser. */
export function keptDecks(): ReadonlySet<string> {
  try {
    return new Set(
      Object.keys(localStorage)
        .filter((key) => key.startsWith(PREFIX))
        .map((key) => key.slice(PREFIX.length)),
    )
  } catch {
    return new Set()
  }
}

const changedAt = (key: string): number => {
  const kept: unknown = JSON.parse(localStorage.getItem(key) ?? 'null')
  return isRecord(kept) && isCount(kept.at) ? kept.at : 0
}

/** Keeps the unsaved changes of a deck; false when the browser has no room for them. */
export function keepDraft(deckId: string, draft: Draft, now: number = Date.now()): boolean {
  try {
    localStorage.setItem(keyOf(deckId), JSON.stringify({ ...draft, at: now }))
    const others = [...keptDecks()].filter((id) => id !== deckId).map(keyOf)
    for (const old of others.sort((a, b) => changedAt(b) - changedAt(a)).slice(KEPT_DRAFTS - 1))
      localStorage.removeItem(old)
    return true
  } catch {
    return false
  }
}

/** Forgets the unsaved changes of a deck: they are saved, or dropped. */
export function dropKept(deckId: string): void {
  try {
    localStorage.removeItem(keyOf(deckId))
  } catch {
    // A browser that keeps nothing has nothing to forget.
  }
}
