/** The words the table and its log share: names in a row and what a target is called. The log's own load behind the table. */
import type { Target } from '@/protocol/generated'
import type { EventNames } from './eventText'

/** "A", "A and B", "A, B and C". */
export function joinWords(items: readonly string[]): string {
  const last = items.at(-1)
  if (last === undefined) return ''
  return items.length === 1 ? last : `${items.slice(0, -1).join(', ')} and ${last}`
}

/** The name of a player or an object a spell, ability or effect names. */
export function targetName(target: Target, n: EventNames): string {
  return 'Player' in target ? n.seat(target.Player) : n.card(target.Object.id)
}
