/** The words of the chat: who somebody is and why a line was not taken. */
import type { ChatGif, ChatPerson, ChatRefusal } from '@/protocol/generated'
import { MAX_CHAT_CHARS, watches } from '@/play/talk'

/** The mark behind a name: nothing for a player, else that they watch and whether they see a hand. */
export function watchMark(person: ChatPerson | undefined): string | null {
  if (person === undefined || !watches(person.who)) return null
  return person.sees_hands === true ? 'watching, sees hands' : 'watching'
}

/** A GIF where only words fit. */
export const gifWords = (gif: ChatGif): string => (gif.title === '' ? 'GIF' : `GIF: ${gif.title}`)

/** `ms` as whole seconds to wait, never none. */
function seconds(ms: number): string {
  const whole = Math.max(1, Math.ceil(ms / 1000))
  return whole === 1 ? '1 second' : `${whole} seconds`
}

/** Why the last thing said was not taken, in one short sentence. */
export function refusalText(reason: ChatRefusal): string {
  if (reason === 'TooLong') return `That is too long: ${MAX_CHAT_CHARS} characters at most.`
  if (typeof reason === 'object' && 'TooManyLines' in reason)
    return `Not sent. Try again in ${seconds(reason.TooManyLines.wait_ms)}.`
  if (typeof reason === 'object' && 'TooManyReactions' in reason)
    return `Too many reactions. Try again in ${seconds(reason.TooManyReactions.wait_ms)}.`
  if (reason === 'LineIsFull') return 'That line has no room for another emoji.'
  if (reason === 'NoSuchGif') return 'That GIF could not be sent.'
  return 'That could not be sent.'
}
