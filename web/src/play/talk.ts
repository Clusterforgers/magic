/** The table's chat as the store holds it (docs/chat.md): who said a line, and how the server's lists come in. No React. */
import type {
  ChatGif,
  ChatLine as WireLine,
  ChatPerson,
  ChatReaction,
  ChatRefusal,
  ChatWho,
  ObjectId,
  PlayerId,
  WatcherView,
} from '@/protocol/generated'

/** The longest chat line the server accepts, in characters (`MAX_CHAT_CHARS` in `crates/mtg-protocol/src/chat.rs`). */
export const MAX_CHAT_CHARS = 500

/** Who watches as the people the chat can call: each account once, by the number its lines carry. */
export function watchedPeople(watchers: readonly WatcherView[]): ChatPerson[] {
  const people = new Map<number, ChatPerson>()
  for (const { number, name, sees_hands } of watchers)
    if (number !== undefined)
      people.set(number, {
        who: { Watcher: number },
        name,
        ...(sees_hands === true ? { sees_hands } : {}),
      })
  return [...people.values()]
}

/** One line of table chat. */
export interface ChatLine {
  /** The seat that said it; a number past the seats for a watcher. */
  from: PlayerId
  text: string
  /** A line the table says about the seat (a deck drawn at random), not one the seat typed. */
  table?: true
  /** The server's number of the line; the page's own lines have none. */
  line?: number
  /** Who said it, by the name they had then. */
  by?: ChatPerson
  /** The GIF the line is; its text is empty then. */
  gif?: ChatGif
  /** Whom it calls with `@name`. */
  calls?: readonly ChatPerson[]
}

/** An emoji somebody shows the table for a moment. */
export interface TableReaction {
  emoji: string
  by: ChatPerson
  /** The object on the stack it is about. */
  about?: ObjectId | undefined
}

/** The reactions of the lines that have some, by the line's number. */
export type LineReactionMap = ReadonlyMap<number, readonly ChatReaction[]>

/** `map` with the reactions of one line set; a line without any leaves it. */
export function withReactions(
  map: LineReactionMap,
  line: number,
  reactions: readonly ChatReaction[],
): LineReactionMap {
  const next = new Map(map)
  if (reactions.length === 0) next.delete(line)
  else next.set(line, reactions)
  return next
}

/** The reactions the server's list of lines came with. */
export const reactionsOf = (lines: readonly WireLine[]): LineReactionMap =>
  new Map(lines.flatMap((line) => (line.reactions === undefined ? [] : [[line.line, line.reactions]])))

/** Who this page is in the chat: its seat, or its number as a watcher. */
export interface ChatSelf {
  seat: PlayerId | null
  watcher: number | null
}

/** Why the last thing said was not taken; `at` tells two refusals of one kind apart. */
export interface ChatRefused {
  reason: ChatRefusal
  at: number
}

/** How many of the most recent chat lines the store keeps. */
export const CHAT_LIMIT = 200

/** A line off the wire as the store keeps it. */
export function lineOf(wire: WireLine): ChatLine {
  return {
    from: wire.from,
    text: wire.text,
    line: wire.line,
    by: wire.by,
    ...(wire.gif === undefined ? {} : { gif: wire.gif }),
    ...(wire.calls === undefined ? {} : { calls: wire.calls }),
  }
}

/** `chat` with one line added, keeping only the newest `CHAT_LIMIT`. */
export function appendChat(chat: readonly ChatLine[], line: ChatLine): readonly ChatLine[] {
  return [...chat, line].slice(-CHAT_LIMIT)
}

/**
 * `chat` after the server's list of the latest lines: older ones and the page's own stay in front, and a line the page
 * holds already keeps its reference, so what was read stays read after a reconnect.
 */
export function mergeRoom(chat: readonly ChatLine[], lines: readonly WireLine[]): readonly ChatLine[] {
  const first = lines[0]?.line
  if (first === undefined) return chat
  const known = new Map(chat.map((line) => [line.line, line]))
  const older = chat.filter((line) => line.line === undefined || line.line < first)
  return [...older, ...lines.map((wire) => known.get(wire.line) ?? lineOf(wire))].slice(-CHAT_LIMIT)
}

/** Whether two people are the same one. Somebody who gave up their seat is nobody any more. */
export function sameWho(a: ChatWho, b: ChatWho): boolean {
  if (a === 'Gone' || b === 'Gone') return false
  if ('Seat' in a) return 'Seat' in b && a.Seat === b.Seat
  return 'Watcher' in b && a.Watcher === b.Watcher
}

/** This page as a person of the chat; null before it knows. */
export function selfWho(self: ChatSelf): ChatWho | null {
  if (self.watcher !== null) return { Watcher: self.watcher }
  return self.seat === null ? null : { Seat: self.seat }
}

/** Whether this page said `line`. */
export function isOwnLine(line: ChatLine, self: ChatSelf): boolean {
  if (line.by === undefined) return self.watcher === null && line.from === self.seat
  const me = selfWho(self)
  return me !== null && sameWho(line.by.who, me)
}

/** Whether a person watches rather than plays. */
export function watches(who: ChatWho): boolean {
  return who !== 'Gone' && 'Watcher' in who
}

/** Whether `line` calls this page's person by name. */
export function callsSelf(line: ChatLine, self: ChatSelf): boolean {
  const me = selfWho(self)
  return me !== null && line.calls?.some((person) => sameWho(person.who, me)) === true
}

/**
 * The newest line of `lines` that calls this page's person and came while it was away: past the last one it holds. A
 * page that holds none has just opened and is called by nothing old.
 */
export function missedCall(
  chat: readonly ChatLine[],
  lines: readonly WireLine[],
  self: ChatSelf,
): ChatLine | null {
  const last = chat.findLast((line) => line.line !== undefined)?.line
  if (last === undefined) return null
  const missed = lines.findLast((line) => line.line > last && callsSelf(lineOf(line), self))
  return missed === undefined ? null : lineOf(missed)
}
