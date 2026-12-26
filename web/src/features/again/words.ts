/** The one line beside Play again: whose table it is, and who waits there already. */
import type { GameSeat, NextGame } from '@/protocol/generated'

/** "Ada", "Ada and Bo", "Ada, Bo and Cy". */
export function together(names: readonly string[]): string {
  const last = names.at(-1) ?? ''
  return names.length < 2 ? last : `${names.slice(0, -1).join(', ')} and ${last}`
}

/** What the server calls its bots; their seats come along without a word. */
const BOT = /^Bot( \d+)?$| \(bot\)$/

/** The names of the people at a table beside `seat`, in seat order. */
export const peopleBeside = (seats: readonly GameSeat[], seat: number | null): string[] =>
  seats.filter((other) => other.seat !== seat && !BOT.test(other.name)).map((other) => other.name)

/** What the line says: the news once somebody opened the table, else what the button does. */
export function againText(next: NextGame | null, others: readonly string[]): string {
  if (next?.started === true) return 'The next game has begun.'
  if (next !== null && next.here.length > 0)
    return `${together(next.here)} ${next.here.length === 1 ? 'is' : 'are'} waiting for you.`
  return others.length === 0 ? 'Same decks, same rules.' : `With ${together(others)}, same decks.`
}

/** Whether somebody sits at the next table already. */
export const someoneWaits = (next: NextGame | null): boolean =>
  next !== null && (next.started || next.here.length > 0)
