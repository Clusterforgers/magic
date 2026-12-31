/**
 * Asks KLIPY for GIFs from the reader's own browser, as its rules want it (docs/chat.md, GIFs): nothing goes over our
 * server, no picture is kept and the results stay in their order. A request says the words searched for, the key of the
 * site and a number that is new with every page, and nothing about the person, the game or the page.
 */
import type { ChatGif, FavouriteGif } from '@/protocol/generated'
import { isMedia, isSide, MOST_TEXT } from './media'

/** Where the service answers. */
const API = 'https://api.klipy.com/api/v1'

/** How many pictures one page of results holds. */
export const PER_PAGE = 24

/** The service asks for a stable number of the person; this one is new with every page and stands for nobody. */
const nobody = typeof crypto.randomUUID === 'function' ? crypto.randomUUID() : String(Math.random()).slice(2)

/** One page of results. */
export interface GifPage {
  gifs: readonly FavouriteGif[]
  /** Whether there is another page. */
  more: boolean
}

/** What asks: the browser's `fetch`, or a stub in a test. */
export type Fetch = (url: string, init?: RequestInit) => Promise<Response>

type Fields = Readonly<Record<string, unknown>>

const fields = (value: unknown): Fields | null =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Fields) : null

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

/** One item of an answer as a GIF with its small picture, or null for an advert and whatever has no picture. */
function found(item: unknown): FavouriteGif | null {
  const { slug, title, file, type } = fields(item) ?? {}
  const sizes = fields(file)
  if (type === 'ad' || typeof slug !== 'string' || slug === '' || slug.length > MOST_TEXT || sizes === null)
    return null
  const small = picture(sizes, ['xs', 'sm', 'md'])
  const large = picture(sizes, ['md', 'sm', 'hd'])
  if (small === null || large === null) return null
  const words = typeof title === 'string' ? title.slice(0, 200) : ''
  return { small: small.url, gif: { id: slug, title: words, ...large } }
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

/** The key has no request left: it holds a number for each hour, for everybody on the site together. */
export class GifLimitError extends Error {}

/** How long nothing more is asked once the limit was met, in ms: a refused request may count too. */
export const QUIET_MS = 60_000

/** How long an answer may take, in ms. */
const PATIENCE_MS = 15_000

// The answers of this page, so the same words are not asked twice.
const answers = new Map<string, Promise<GifPage>>()
const come = new Set<string>()
let quietUntil = 0

const answerKey = (words: string, page: number): string =>
  `${page} ${words.trim().replace(/\s+/g, ' ').toLowerCase()}`

/** Whether the answer for `words` is here already, so showing it asks nothing. */
export const isAnswered = (words: string, page: number): boolean => come.has(answerKey(words, page))

/** Forgets every answer and the limit, for a test. */
export function forgetAnswers(): void {
  answers.clear()
  come.clear()
  quietUntil = 0
}

/** The GIFs for `words`, or what is popular when there are none, asked once a page; `page` counts from 1. */
export function askGifs(key: string, words: string, page: number, ask: Fetch = fetch): Promise<GifPage> {
  const about = answerKey(words, page)
  const known = answers.get(about)
  if (known !== undefined) return known
  if (Date.now() < quietUntil) return Promise.reject(new GifLimitError())
  const answer = request(key, words.trim(), page, ask)
  answers.set(about, answer)
  answer.then(
    () => come.add(about),
    () => answers.delete(about),
  )
  return answer
}

async function request(key: string, wanted: string, page: number, ask: Fetch): Promise<GifPage> {
  const query = new URLSearchParams({
    page: String(page),
    per_page: String(PER_PAGE),
    customer_id: nobody,
    // The strictest filter the service has.
    content_filter: 'high',
    ...(wanted === '' ? {} : { q: wanted }),
  })
  const path = `${API}/${encodeURIComponent(key)}/gifs/${wanted === '' ? 'trending' : 'search'}`
  const response = await ask(`${path}?${query}`, { ...QUIET, signal: AbortSignal.timeout(PATIENCE_MS) })
  if (response.status === 429 || (!response.ok && response.headers.get('x-ratelimit-remaining') === '0')) {
    quietUntil = Date.now() + QUIET_MS
    throw new GifLimitError()
  }
  if (!response.ok) throw new Error(`the GIF service answered ${response.status}`)
  return readPage(await response.json())
}

/** Tells the service that a GIF was used, as it asks; nobody waits for it, a failure changes nothing and none is told at the limit. */
export function tellShared(key: string, gif: ChatGif, words: string, ask: Fetch = fetch): void {
  if (Date.now() < quietUntil) return
  void ask(`${API}/${encodeURIComponent(key)}/gifs/share/${encodeURIComponent(gif.id)}`, {
    ...QUIET,
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ customer_id: nobody, q: words.trim() }),
  }).catch(() => undefined)
}
