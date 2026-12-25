/** What this browser hears of the talk (docs/chat.md): its own setting, told to nobody. */
import { useSyncExternalStore } from 'react'
import { isOwnLine, watches } from './talk'
import type { ChatLine, ChatSelf } from './talk'
import type { ChatPerson } from '@/protocol/generated'

/** The choices, kept in this browser until they are changed. */
export interface TalkPrefs {
  /** What spectators write and react with is shown. */
  spectators: boolean
  /** Reactions to the table are shown. */
  reactions: boolean
  /** New lines show as bubbles while the chat is closed. */
  bubbles: boolean
  /** Whether GIFs load at once, on a press or never: loading one tells the service this browser's address. */
  gifs: 'show' | 'press' | 'never'
  /** The names of muted people, in lower case. */
  muted: readonly string[]
}

/** The key of the browser's storage. */
export const TALK_PREFS_KEY = 'mtg.talk'

/** Everything is heard until somebody chooses otherwise. */
export const DEFAULT_TALK: TalkPrefs = {
  spectators: true,
  reactions: true,
  bubbles: true,
  gifs: 'show',
  muted: [],
}

function read(text: string | null): TalkPrefs {
  if (text === null) return DEFAULT_TALK
  try {
    const kept: unknown = JSON.parse(text)
    if (typeof kept !== 'object' || kept === null) return DEFAULT_TALK
    const { spectators, reactions, bubbles, gifs, muted } = kept as Record<string, unknown>
    return {
      spectators: spectators !== false,
      reactions: reactions !== false,
      bubbles: bubbles !== false,
      gifs: gifs === 'press' || gifs === 'never' ? gifs : 'show',
      muted: Array.isArray(muted) ? muted.filter((name): name is string => typeof name === 'string') : [],
    }
  } catch {
    return DEFAULT_TALK
  }
}

let known: { text: string | null; prefs: TalkPrefs } | null = null
const listeners = new Set<() => void>()

/** The choices now; the same object until one changes. */
export function talkPrefs(): TalkPrefs {
  let text: string | null = null
  try {
    text = window.localStorage.getItem(TALK_PREFS_KEY)
  } catch {
    // A browser that keeps nothing: what was chosen holds for this page.
    return known?.prefs ?? DEFAULT_TALK
  }
  if (known === null || known.text !== text) known = { text, prefs: read(text) }
  return known.prefs
}

/** Changes some of the choices. */
export function setTalkPrefs(change: Partial<TalkPrefs>): void {
  const prefs = { ...talkPrefs(), ...change }
  const text = JSON.stringify(prefs)
  known = { text, prefs }
  try {
    window.localStorage.setItem(TALK_PREFS_KEY, text)
  } catch {
    // Kept for this page alone.
  }
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

/** The choices, following every change. */
export const useTalkPrefs = (): TalkPrefs => useSyncExternalStore(subscribe, talkPrefs, () => DEFAULT_TALK)

/** Whether `name` is muted. */
export const isMuted = (prefs: TalkPrefs, name: string): boolean => prefs.muted.includes(name.toLowerCase())

/** Mutes `name` or hears them again. A name and not a seat: it holds in the next game too. */
export function setMuted(name: string, on: boolean): void {
  const wanted = name.toLowerCase()
  const others = talkPrefs().muted.filter((each) => each !== wanted)
  setTalkPrefs({ muted: on ? [...others, wanted] : others })
}

/** Whether what `person` says and shows is to be seen here. */
export function hearsPerson(prefs: TalkPrefs, person: ChatPerson | undefined): boolean {
  if (person === undefined) return true
  if (!prefs.spectators && watches(person.who)) return false
  return !isMuted(prefs, person.name)
}

/** The lines of `chat` to show: all of one's own, and what is heard of the others; the same list when that is all of it. */
export function heardLines(prefs: TalkPrefs, chat: readonly ChatLine[], self: ChatSelf): readonly ChatLine[] {
  if (prefs.spectators && prefs.muted.length === 0) return chat
  return chat.filter((line) => isOwnLine(line, self) || hearsPerson(prefs, line.by))
}
