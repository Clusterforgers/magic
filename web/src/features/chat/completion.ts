/** What is being typed at the caret of the chat's box: the start of an emoji's name or of a person's. Pure. */
import type { ChatPerson } from '@/protocol/generated'

/** The piece of the box a list may finish: from `start` up to the caret. */
export interface Typing {
  kind: 'emoji' | 'person'
  start: number
  query: string
}

/** How many letters after `:` open the list, so `:D` and `:)` stay what they are. */
const EMOJI_LETTERS = 2

/** What stands before the caret and can be finished; null when nothing is. */
export function typingAt(text: string, caret: number): Typing | null {
  const before = text.slice(0, caret)
  const emoji = /(?<![\w:]):([a-z0-9_+-]+)$/i.exec(before)
  if (emoji?.[1] !== undefined && emoji[1].length >= EMOJI_LETTERS)
    return { kind: 'emoji', start: emoji.index, query: emoji[1] }
  // A name may hold spaces, so everything since the sign may be its start; `findPeople` says whether it is.
  const person = /(?<![\p{L}\p{N}@])@([^@]{0,40})$/u.exec(before)
  return person === null ? null : { kind: 'person', start: person.index, query: person[1] ?? '' }
}

/** The people `query` may be the start of: by the whole name first, then by a later word of it. */
export function findPeople(people: readonly ChatPerson[], query: string, most: number): ChatPerson[] {
  const wanted = query.toLowerCase()
  const whole = people.filter((person) => person.name.toLowerCase().startsWith(wanted))
  const later = people.filter(
    (person) => !whole.includes(person) && person.name.toLowerCase().includes(` ${wanted}`),
  )
  return [...whole, ...later].slice(0, most)
}

/** The box after `put` took the place of `typing`, with one space behind it, and where the caret then stands. */
export function completed(
  text: string,
  caret: number,
  start: number,
  put: string,
): { text: string; caret: number } {
  const after = text.slice(caret)
  const gap = after.startsWith(' ') ? '' : ' '
  const head = `${text.slice(0, start)}${put}`
  return { text: `${head}${gap}${after}`, caret: head.length + 1 }
}
