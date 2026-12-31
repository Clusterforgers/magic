/** The facts of a game that lobbies, lists and the table's messages share: its result and the deck a seat shows. */
import type { GameResult, SeatDeck } from '@/protocol/generated'
import { isCount, isOneKey, isRecord, isText } from './check'

/** True for a game result: `"Draw"`, `{ Winner: seat }` or `{ Team: team }`. */
export function isGameResult(value: unknown): value is GameResult {
  return (
    value === 'Draw' || (isRecord(value) && isOneKey(value) && (isCount(value.Winner) || isCount(value.Team)))
  )
}

/**
 * The deck a seat shows the table: its name and format, how many cards are played by hand and how many rules of the
 * format it breaks (a server from before that warning sends none, read as zero). Null when a fact is missing.
 */
export function readSeatDeck(value: unknown): SeatDeck | null {
  if (!isRecord(value) || !isText(value.name) || !isText(value.format) || !isCount(value.manual_cards))
    return null
  const warnings = value.warnings === undefined ? 0 : value.warnings
  if (!isCount(warnings)) return null
  return { name: value.name, format: value.format, manual_cards: value.manual_cards, warnings }
}
