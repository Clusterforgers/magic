/** What a phone says of the stack in words: what the top ability does and what waits below it. It loads behind the table, for the glossary is large. */
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { termFor } from '@/lib/glossary'
import { abilitySays } from './abilitySays'
import type { StackGroup } from './stackGroups'

type Objects = Readonly<Record<ObjectId, ObjectView>>

/** What the note under a phone's hand says of the stack; both empty for a spell alone on it. */
export interface StackWords {
  /** What the top ability does, whole ("You gain 1 life."), or nothing for a spell, whose card says it. */
  says: string
  /** What waits below the top item ("Merfolk Sovereign, then 2 more"), or nothing. */
  next: string
}

/**
 * The effect of the ability `text` as a sentence; a keyword alone ("Storm", "Cascade") with what it means, for its card
 * prints no more than the word.
 */
function effectOf(text: string): string {
  const effect = abilitySays(text)
  if (effect === '') return ''
  const term = /^[\p{L}' ]{1,24}$/u.test(effect) ? termFor(effect) : undefined
  const words = term === undefined ? effect : `${term.title}: ${abilitySays(term.text)}`
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}.`
}

/** The words of the note for the stack in `groups`, top first. */
export function stackWords(groups: readonly StackGroup[], objects: Objects): StackWords {
  const [top, below] = groups
  const object = top === undefined ? undefined : objects[top.ids[0] ?? 0]
  if (top === undefined || object === undefined) return { says: '', next: '' }
  const says = object.kind === 'Ability' && object.rules_text !== undefined ? effectOf(object.rules_text) : ''
  const nextName = below === undefined ? undefined : objects[below.ids[0] ?? 0]?.name
  if (below === undefined || nextName === undefined) return { says, next: '' }
  const times = below.ids.length > 1 ? ` ×${below.ids.length}` : ''
  const rest = groups.slice(2).reduce((sum, group) => sum + group.ids.length, 0)
  return { says, next: `${nextName}${times}${rest > 0 ? `, then ${rest} more` : ''}` }
}
