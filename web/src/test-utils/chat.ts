/** Lines of the table's chat as the server sends them. */
import type { ChatPerson, ServerMessage, WatcherView } from '@/protocol/generated'

let numbered = 1000

/** A person at the table: seat `seat` by the name `name`. */
export const seatedPerson = (seat: number, name = `Player ${seat}`): ChatPerson => ({
  who: { Seat: seat },
  name,
})

/** Somebody who watches: number `number` by the name `name`, seeing hands when `hands`. */
export const watchingPerson = (number: number, name: string, hands = false): ChatPerson => ({
  who: { Watcher: number },
  name,
  ...(hands ? { sees_hands: true } : {}),
})

/** `people` who watch, as the list of spectators names them. */
export const listed = (people: readonly ChatPerson[]): WatcherView[] =>
  people.flatMap(({ who, name, sees_hands }) =>
    typeof who === 'object' && 'Watcher' in who
      ? [{ name, number: who.Watcher, ...(sees_hands === true ? { sees_hands } : {}) }]
      : [],
  )

/** The message for a line said by a seat, or by `by`; every line gets a higher number than the one before. */
export function chatLine(
  from: number,
  text: string,
  by: ChatPerson = seatedPerson(from),
): Extract<ServerMessage, { type: 'Chat' }> {
  numbered += 1
  return { type: 'Chat', line: numbered, from, by, text }
}
