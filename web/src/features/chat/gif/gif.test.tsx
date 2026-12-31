//! Goal: GIFs are asked for only with a key and only after a press, a request says nothing about the person or the game, whatever the service answers only its own moving pictures are offered, and each reader decides whether one loads.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { lineOf } from '@/play/talk'
import { setTalkPrefs, TALK_PREFS_KEY } from '@/play/talkPrefs'
import type { TalkPrefs } from '@/play/talkPrefs'
import type { ChatGif } from '@/protocol/generated'
import { chatLine, seatedPerson } from '@/test-utils/chat'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { ChatBox } from '../ChatBox'
import { REST_MS } from './GifPicker'
import { resetKept } from './keptGifs'
import { askGifs, forgetAnswers, PER_PAGE, readPage } from './klipy'
import { isMedia } from './media'

/** A size of an item in the shape the service's documentation shows. */
const size = (name: string, width: number, height: number) => ({
  gif: { url: `https://static.klipy.com/ii/ab/${name}.gif`, width, height, size: 1000 },
  webp: { url: `https://static.klipy.com/ii/ab/${name}.webp`, width, height, size: 500 },
  jpg: { url: `https://static.klipy.com/ii/ab/${name}.jpg`, width, height, size: 100 },
  mp4: { url: `https://static.klipy.com/ii/ab/${name}.mp4`, width, height, size: 300 },
})
const item = (slug: string, change: object = {}) => ({
  id: 1,
  slug,
  title: `The ${slug}`,
  type: 'gif',
  file: {
    hd: size(`${slug}-hd`, 900, 600),
    md: size(`${slug}-md`, 300, 200),
    sm: size(`${slug}-sm`, 150, 100),
    xs: size(`${slug}-xs`, 90, 60),
  },
  ...change,
})
const answer = (items: object[], more = false) => ({
  result: true,
  data: { data: items, current_page: 1, per_page: PER_PAGE, has_next: more },
})

const asked: { url: string; init: RequestInit }[] = []
let reply: () => Response

beforeEach(() => {
  asked.length = 0
  forgetAnswers()
  resetKept()
  window.localStorage.clear()
  reply = () => Response.json(answer([item('cat'), item('dog')], true))
  vi.stubGlobal('fetch', (url: string, init: RequestInit = {}) => {
    asked.push({ url, init })
    return Promise.resolve(reply())
  })
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
  act(() => setTalkPrefs({ gifs: 'show' }))
  window.localStorage.removeItem(TALK_PREFS_KEY)
})

describe('an answer of the service', () => {
  it.each<[string, object, string | null]>([
    ['a GIF', {}, 'cat-md.webp'],
    ['one without a webp', { file: { md: { gif: size('cat-md', 300, 200).gif } } }, 'cat-md.gif'],
    ['one with small sizes alone', { file: { sm: size('cat-sm', 150, 100) } }, 'cat-sm.webp'],
    ['an advert', { type: 'ad' }, null],
    ['one without a name', { slug: null }, null],
    ['one without pictures', { file: {} }, null],
    [
      'a picture elsewhere',
      { file: { md: { gif: { url: 'https://example.com/a.gif', width: 1, height: 1 } } } },
      null,
    ],
    ['a picture without a size', { file: { md: { gif: { url: 'https://static.klipy.com/a.gif' } } } }, null],
  ])('%s', (_name, change, expected) => {
    const page = readPage(answer([item('cat', change), item('dog')]))
    const sent = page.gifs.find(({ gif }) => gif.id === 'cat')
    expect(sent?.gif.url.split('/').at(-1) ?? null).toBe(expected)
    expect(page.gifs.at(-1)?.gif.id, 'the others stay, in their order').toBe('dog')
  })

  it.each([null, [], 'no', {}, { data: null }, { data: { data: 'x' } }])('%o is none', (wrong) => {
    expect(() => readPage(wrong)).toThrow()
  })

  it.each<[string, boolean]>([
    ['https://static.klipy.com/a/b-c_1.gif', true],
    ['https://static.klipy.com/a.webp', true],
    ['https://static.klipy.com.example.com/a.gif', false],
    ['http://static.klipy.com/a.gif', false],
    ['https://static.klipy.com/a.gif?to=ada', false],
    ['https://static.klipy.com/../a.gif', false],
    ['https://static.klipy.com//a.gif', false],
    ['https://static.klipy.com/a.svg', false],
    ['javascript:alert(1)', false],
  ])('%s is a picture of theirs: %s', (url, expected) => expect(isMedia(url)).toBe(expected))
})

describe('a request', () => {
  it.each<[string, string, string]>([
    ['words', ' happy cat ', 'search'],
    ['no words', '  ', 'trending'],
  ])('with %s says what is sought and nothing else', async (_name, words, path) => {
    await askGifs('a/key', words, 2)
    const { url, init } = must(asked[0])
    const at = new URL(url)
    expect(at.origin + at.pathname).toBe(`https://api.klipy.com/api/v1/a%2Fkey/gifs/${path}`)
    const query = Object.fromEntries(at.searchParams)
    expect(query).toMatchObject({ page: '2', per_page: String(PER_PAGE), content_filter: 'high' })
    expect(query.q).toBe(path === 'search' ? 'happy cat' : undefined)
    expect(
      Object.keys(query).filter(
        (name) => !['page', 'per_page', 'content_filter', 'q', 'customer_id'].includes(name),
      ),
    ).toEqual([])
    expect(init).toMatchObject({ credentials: 'omit', referrerPolicy: 'no-referrer' })
  })
})

describe('the picker', () => {
  const settle = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms))
  function open(gifKey: string | null) {
    vi.useFakeTimers()
    const sendGif = vi.fn((_gif: ChatGif) => true)
    renderTable({ seats: 2, ui: <ChatBox />, session: { sendGif }, state: (state) => ({ ...state, gifKey }) })
    return sendGif
  }

  it('is not there without a key, and nothing is asked', async () => {
    open(null)
    fireEvent.click(screen.getByRole('button', { name: 'Emoji' }))
    await settle(5000)
    expect(screen.queryByRole('button', { name: 'GIF' })).toBeNull()
    expect(asked).toEqual([])
  })

  it('asks nothing until it is opened, once for a word, and sends the GIF that is pressed', async () => {
    const sendGif = open('key')
    fireEvent.click(screen.getByRole('button', { name: 'Emoji and GIFs' }))
    await settle(5000)
    expect(asked).toEqual([])
    fireEvent.click(screen.getByRole('button', { name: 'GIF' }))
    await settle()
    expect(asked).toHaveLength(1)
    const search = screen.getByRole('searchbox', { name: 'Search KLIPY' })
    expect(search).toHaveAttribute('placeholder', 'Search KLIPY')
    for (const value of ['h', 'ha', 'happy']) fireEvent.change(search, { target: { value } })
    await settle(REST_MS)
    expect(asked).toHaveLength(2)
    fireEvent.click(screen.getByRole('button', { name: 'The dog' }))
    expect(sendGif).toHaveBeenCalledExactlyOnceWith({
      id: 'dog',
      title: 'The dog',
      url: 'https://static.klipy.com/ii/ab/dog-md.webp',
      width: 300,
      height: 200,
    })
    const told = must(asked[2])
    expect(told.url).toBe('https://api.klipy.com/api/v1/key/gifs/share/dog')
    expect(told.init.method).toBe('POST')
    expect(Object.keys(JSON.parse(String(told.init.body)) as object)).toEqual(['customer_id', 'q'])
    expect(screen.queryByRole('group', { name: 'GIFs' })).toBeNull()
  })

  it('adds the next page behind the first', async () => {
    open('key')
    fireEvent.click(screen.getByRole('button', { name: 'Emoji and GIFs' }))
    fireEvent.click(screen.getByRole('button', { name: 'GIF' }))
    await settle()
    reply = () => Response.json(answer([item('owl')]))
    fireEvent.click(screen.getByRole('button', { name: 'More GIFs' }))
    await settle()
    const names = screen
      .getAllByRole('button', { name: /^The / })
      .map((each) => each.getAttribute('aria-label'))
    expect(names).toEqual(['The cat', 'The dog', 'The owl'])
    expect(screen.queryByRole('button', { name: 'More GIFs' })).toBeNull()
  })

  it.each<[string, () => Response, string]>([
    ['a refusal', () => new Response('', { status: 500 }), 'GIFs cannot be loaded now.'],
    ['no JSON', () => new Response('<html>'), 'GIFs cannot be loaded now.'],
    ['no result', () => Response.json(answer([])), 'No GIF found.'],
  ])('says so after %s', async (_name, wrong, words) => {
    reply = wrong
    open('key')
    fireEvent.click(screen.getByRole('button', { name: 'Emoji and GIFs' }))
    fireEvent.click(screen.getByRole('button', { name: 'GIF' }))
    await settle()
    expect(screen.getByText(words)).toBeInTheDocument()
  })
})

describe('a GIF in the chat', () => {
  const gif: ChatGif = {
    id: 'cat',
    url: 'https://static.klipy.com/cat.gif',
    width: 300,
    height: 200,
    title: 'Cat',
  }
  const pictures = () => document.querySelectorAll('img[data-slot="chat-gif"]')
  function show(gifs: TalkPrefs['gifs'], change: Partial<ChatGif> = {}) {
    act(() => setTalkPrefs({ gifs }))
    const line = lineOf({ ...chatLine(1, '', seatedPerson(1, 'Bo')), gif: { ...gif, ...change } })
    renderTable({ seats: 2, ui: <ChatBox />, state: (state) => ({ ...state, chat: [line] }) })
  }

  it('loads at once without saying where from', () => {
    show('show')
    expect(must(pictures()[0])).toHaveAttribute('referrerpolicy', 'no-referrer')
    expect(must(pictures()[0])).toHaveAttribute('alt', 'GIF: Cat')
  })

  it('loads on a press', () => {
    show('press')
    expect(pictures()).toHaveLength(0)
    fireEvent.click(screen.getByRole('button', { name: 'Show GIF: Cat' }))
    expect(pictures()).toHaveLength(1)
  })

  it.each<[string, TalkPrefs['gifs'], Partial<ChatGif>]>([
    ['never', 'never', {}],
    ['from another host', 'show', { url: 'https://example.com/cat.gif' }],
  ])('stays words: %s', (_name, gifs, change) => {
    show(gifs, change)
    expect(pictures()).toHaveLength(0)
    expect(screen.getByRole('log', { name: 'Chat' })).toHaveTextContent('Bo: GIF: Cat')
  })
})

// Last, for it throws away the modules the tests above share.
describe('the page number', () => {
  it('names the page by a number that a new page does not keep', async () => {
    const numberOf = (url: string) => new URL(url).searchParams.get('customer_id')
    await askGifs('k', 'a', 1)
    await askGifs('k', 'b', 1)
    vi.resetModules()
    const fresh = await import('./klipy')
    await fresh.askGifs('k', 'a', 1)
    const [first, second, third] = asked.map(({ url }) => numberOf(url))
    expect(second).toBe(first)
    expect(third).not.toBe(first)
    expect(JSON.stringify(window.localStorage)).not.toContain(first)
  })
})
