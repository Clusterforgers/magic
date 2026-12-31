/** The emoji and symbols of the chat by name (docs/chat.md): the list, the search and what a name becomes in the box. */
import { useEffect, useState } from 'react'
import { comeThrough } from '@/lib/newPage'

/** One entry of the list: what goes into the box, its name first and the words that find it. */
export interface Emoji {
  /** The emoji, or a mana symbol or table mark in its printed form (`{W}`). */
  text: string
  /** The name shown, and further names it answers to. */
  names: readonly string[]
  words: readonly string[]
}

/** A heading of the picker and what stands under it. */
export interface EmojiGroup {
  name: string
  emoji: readonly Emoji[]
}

const entry = (text: string, names: string, words = ''): Emoji => ({
  text,
  names: names.split(','),
  words: words === '' ? [] : words.split(','),
})

/** The symbols the table draws itself. */
const SYMBOLS: EmojiGroup = {
  name: 'Magic',
  emoji: [
    entry('{W}', 'w,white', 'mana,plains'),
    entry('{U}', 'u,blue', 'mana,island'),
    entry('{B}', 'b,black', 'mana,swamp'),
    entry('{R}', 'r,red', 'mana,mountain'),
    entry('{G}', 'g,green', 'mana,forest'),
    entry('{C}', 'c,colorless', 'mana,wastes'),
    entry('{T}', 'tap', 'turn'),
    entry('{Q}', 'untap', 'turn'),
    entry('{X}', 'x_mana', 'mana'),
    ...Array.from({ length: 11 }, (_, n) => entry(`{${n}}`, `mana${n}`, 'mana,generic')),
  ],
}

/** Every entry, by group and by name. */
export interface EmojiBook {
  groups: readonly EmojiGroup[]
  byName: ReadonlyMap<string, Emoji>
}

/** Reads the data file: `😀 grinning smile,happy` a line. */
export function readBook(data: readonly (readonly [string, string])[]): EmojiBook {
  const groups = [
    ...data.map(([name, lines]) => ({
      name,
      emoji: lines.split('\n').map((line) => {
        const [text = '', names = '', words] = line.split(' ')
        return entry(text, names, words)
      }),
    })),
    SYMBOLS,
  ]
  const byName = new Map<string, Emoji>()
  // The table's own symbols come last and win a name.
  for (const group of groups)
    for (const each of group.emoji) for (const name of each.names) byName.set(name, each)
  return { groups, byName }
}

let book: EmojiBook | null = null
let loading: Promise<EmojiBook | null> | null = null

/** The list, loaded the first time somebody needs it; null when it could not be loaded, and the next call tries again. */
export function loadEmoji(): Promise<EmojiBook | null> {
  loading ??= import('./emojiData').then(
    (module) => {
      book = readBook(module.EMOJI_GROUPS)
      return book
    },
    () => {
      loading = null
      return null
    },
  )
  return loading
}

/** The list, or a failure to try again. */
const wantEmoji = (): Promise<EmojiBook> =>
  loadEmoji().then((list) => list ?? Promise.reject(new Error('the emoji did not load')))

/** The list once `wanted` has been true; null until it is loaded. */
export function useEmoji(wanted: boolean): EmojiBook | null {
  const [found, setFound] = useState(book)
  useEffect(() => {
    if (!wanted || found !== null) return undefined
    let live = true
    comeThrough(wantEmoji).then(
      (loaded) => {
        if (live) setFound(loaded)
      },
      () => undefined,
    )
    return () => {
      live = false
    }
  }, [wanted, found])
  return found
}

/** How well `each` answers to `query`, smaller is better; null when it does not. */
function rank(each: Emoji, query: string): number | null {
  if (each.names.includes(query)) return 0
  if (each.names.some((name) => name.startsWith(query))) return 1
  if (each.names.some((name) => name.includes(`_${query}`))) return 2
  if (each.words.some((word) => word.startsWith(query))) return 3
  return each.names.some((name) => name.includes(query)) ? 4 : null
}

/** The entries for `query`, the best first and in the list's order among equals, at most `most`. */
export function findEmoji(from: EmojiBook, query: string, most: number): Emoji[] {
  const wanted = query.toLowerCase()
  const found = from.groups
    .flatMap((group) => group.emoji)
    .flatMap((each) => {
      const at = rank(each, wanted)
      return at === null ? [] : [{ each, at }]
    })
  return found
    .sort((a, b) => a.at - b.at)
    .slice(0, most)
    .map((hit) => hit.each)
}

/** `text` with every `:name:` of the list as its emoji; an unknown name and a time such as 10:30:15 stay as written. */
export function withEmoji(from: EmojiBook, text: string): string {
  return text.replace(/(?<![\w:]):([a-z0-9_+-]+):(?!\w)/gi, (whole, name: string) => {
    return from.byName.get(name.toLowerCase())?.text ?? whole
  })
}

/** Whether `text` is nothing but one to three emoji, which are drawn large. */
export function isOnlyEmoji(text: string): boolean {
  const one = String.raw`(?:\p{Regional_Indicator}{2}|[#*0-9]\uFE0F?\u20E3|\p{Extended_Pictographic}[\uFE0F\p{Emoji_Modifier}]*(?:\u200D\p{Extended_Pictographic}[\uFE0F\p{Emoji_Modifier}]*)*)`
  return new RegExp(String.raw`^(?:${one}\s*){1,3}$`, 'u').test(text)
}
