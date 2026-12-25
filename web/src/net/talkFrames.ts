/** Reads the chat's messages off the wire (docs/chat.md) for `parseFrame`. */
import type { ChatGif, ChatLine, ChatPerson, ChatReaction, ChatRefusal, ChatWho } from '@/protocol/generated'
import { isCount, isFlag, isListOf, isRecord, isText } from './check'

function isWho(value: unknown): value is ChatWho {
  if (value === 'Gone') return true
  return isRecord(value) && (isCount(value.Seat) || isCount(value.Watcher))
}

/** True for a person of the chat. */
export function isChatPerson(value: unknown): value is ChatPerson {
  return (
    isRecord(value) &&
    isWho(value.who) &&
    isText(value.name) &&
    (value.sees_hands === undefined || isFlag(value.sees_hands))
  )
}

/** True for the reactions to a line. */
export const isChatReactions = (value: unknown): value is ChatReaction[] =>
  isListOf(
    value,
    (each): each is ChatReaction => isRecord(each) && isText(each.emoji) && isListOf(each.by, isChatPerson),
  )

/** True for a GIF; whether its address may be loaded is asked where it is shown. */
export const isChatGif = (value: unknown): value is ChatGif =>
  isRecord(value) &&
  isText(value.id) &&
  isText(value.url) &&
  isCount(value.width) &&
  value.width > 0 &&
  isCount(value.height) &&
  value.height > 0 &&
  isText(value.title)

/** True for a line of the chat. */
export function isChatLine(value: unknown): value is ChatLine {
  return (
    isRecord(value) &&
    isCount(value.line) &&
    isCount(value.from) &&
    isChatPerson(value.by) &&
    isText(value.text) &&
    (value.gif === undefined || isChatGif(value.gif)) &&
    (value.calls === undefined || isListOf(value.calls, isChatPerson)) &&
    (value.reactions === undefined || isChatReactions(value.reactions))
  )
}

/** True for a list of chat lines. */
export const isChatLines = (value: unknown): value is ChatLine[] => isListOf(value, isChatLine)

/** True for a list of people. */

/** The reason of a refusal; one this page does not know is worded as such by the reader. */
export function isChatRefusal(value: unknown): value is ChatRefusal {
  return isText(value) || isRecord(value)
}
