/**
 * Asks KLIPY for GIFs from the reader's own browser, as its rules want it (docs/chat.md, GIFs): nothing goes over our
 * server, nothing is kept and the results stay in their order. A request says the words searched for, the key of the
 * site and a number that is new with every page, and nothing about the person, the game or the page.
 */
import type { ChatGif } from '@/protocol/generated'

/** Where the service answers. */
const API = 'https://api.klipy.com/api/v1'

/** Where its pictures lie; the server takes no address off this list (`talk/gif.rs`). */
export const MEDIA = ['https://static.klipy.com/'] as const

/** How many pictures one page of results holds. */
export const PER_PAGE = 24

/** The longest side and the longest text a picture may have (`MAX_GIF_SIDE`, `MAX_GIF_TEXT`). */
const MOST_PX = 4096
const MOST_TEXT = 300

/** The service asks for a stable number of the person; this one is new with every page and stands for nobody. */
const nobody = typeof crypto.randomUUID === 'function' ? crypto.randomUUID() : String(Math.random()).slice(2)

/** One result: the small picture for the grid and the one that is sent. */
export interface FoundGif {
  /** The small one, for the grid. */
  small: ChatGif
  /** The one the table gets. */
  gif: ChatGif
}

/** One page of results. */
export interface GifPage {
  gifs: readonly FoundGif[]
  /** Whether there is another page. */
  more: boolean
}

/** What asks: the browser's `fetch`, or a stub in a test. */
export type Fetch = (url: string, init?: RequestInit) => Promise<Response>

type Fields = Readonly<Record<string, unknown>>

const fields = (value: unknown): Fields | null =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Fields) : null

/** Whether `url` is a picture on a media host of the service and carries nothing else. */
export function isMedia(url: string): boolean {
  const host = MEDIA.find((media) => url.startsWith(media))
  return (
    host !== undefined &&
    url.length <= MOST_TEXT &&
    /^(?!\/|.*(?:\.\.|\/\/))[\w./-]+\.(?:gif|webp)$/.test(url.slice(host.length))
  )
}

const isSide = (value: unknown): value is number =>
  Number.isInteger(value) && Number(value) >= 1 && Number(value) <= MOST_PX

/** The first of `sizes` that `file` holds as a moving picture this page may show. */
function picture(file: Fields, sizes: readonly string[]): Pick<ChatGif, 'url' | 'width' | 'height'> | null {
  for (const size of sizes)
    for (const format of ['webp', 'gif']) {
      const { url, width, height } = fields(fields(file[size])?.[format]) ?? {}
      if (typeof url === 'string' && isMedia(url) && isSide(width) && isSide(height))
        return { url, width, height }
    }
  return null
}

/** One item of an answer as a GIF, or null for an advert and whatever has no picture. */
function found(item: unknown): FoundGif | null {
  const { slug, title, file, type } = fields(item) ?? {}
  const sizes = fields(file)
  if (type === 'ad' || typeof slug !== 'string' || slug === '' || slug.length > MOST_TEXT || sizes === null)
    return null
  const small = picture(sizes, ['xs', 'sm', 'md'])
  const large = picture(sizes, ['md', 'sm', 'hd'])
  if (small === null || large === null) return null
  const about = { id: slug, title: typeof title === 'string' ? title.slice(0, 200) : '' }
  return { small: { ...about, ...small }, gif: { ...about, ...large } }
}

/** Reads an answer of the service; throws when it is none. */
export function readPage(answer: unknown): GifPage {
  const page = fields(fields(answer)?.data)
  if (page === null || !Array.isArray(page.data)) throw new Error('not an answer of the GIF service')
  return {
    gifs: page.data.map(found).filter((gif) => gif !== null),
    more: page.has_next === true,
  }
}

/** Nothing of the page or the browser's cookies goes along. */
const QUIET = { credentials: 'omit', referrerPolicy: 'no-referrer' } as const

/** The GIFs for `words`, or what is popular when there are none; `page` counts from 1. */
export async function askGifs(
  key: string,
  words: string,
  page: number,
  signal: AbortSignal,
  ask: Fetch = fetch,
): Promise<GifPage> {
  const wanted = words.trim()
  const query = new URLSearchParams({
    page: String(page),
    per_page: String(PER_PAGE),
    customer_id: nobody,
    // The strictest filter the service has.
    content_filter: 'high',
    ...(wanted === '' ? {} : { q: wanted }),
  })
  const path = `${API}/${encodeURIComponent(key)}/gifs/${wanted === '' ? 'trending' : 'search'}`
  const response = await ask(`${path}?${query}`, { ...QUIET, signal })
  if (!response.ok) throw new Error(`the GIF service answered ${response.status}`)
  return readPage(await response.json())
}

/** Tells the service that a GIF was used, as it asks; nobody waits for it and a failure changes nothing. */
export function tellShared(key: string, gif: ChatGif, words: string, ask: Fetch = fetch): void {
  void ask(`${API}/${encodeURIComponent(key)}/gifs/share/${encodeURIComponent(gif.id)}`, {
    ...QUIET,
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ customer_id: nobody, q: words.trim() }),
  }).catch(() => undefined)
}
