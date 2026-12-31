//! Goal: a known GIF goes with one press from the row over the emoji, the star keeps a GIF from the results and from a line without sending it, the picker asks nothing of the service while it holds the reader's own, says when the limit is met and goes on with them, finds them by name, lets a gone one be taken away, and loads no picture for whoever wants a press, none or no motion.
import { act, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import type { AuthStore } from '@/features/auth/store'
import { lineOf } from '@/play/talk'
import { setTalkPrefs } from '@/play/talkPrefs'
import type { TalkPrefs } from '@/play/talkPrefs'
import type { ChatGif, FavouriteGif, UserView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { chatLine, seatedPerson } from '@/test-utils/chat'
import { renderTable } from '@/test-utils/tableHarness'
import { ChatBox } from '../ChatBox'
import { namedGifs, REST_MS } from './GifPicker'
import { keptGifs, keptKey, resetKept } from './keptGifs'
import { forgetAnswers, QUIET_MS } from './klipy'

const kept = (id: string): FavouriteGif => ({
  gif: { id, title: `The ${id}`, url: `https://static.klipy.com/${id}.webp`, width: 300, height: 200 },
  small: `https://static.klipy.com/${id}-xs.webp`,
})
const item = (slug: string) => {
  const webp = { url: `https://static.klipy.com/${slug}.webp`, width: 300, height: 200 }
  return { slug, title: `The ${slug}`, type: 'gif', file: { md: { webp }, xs: { webp } } }
}

const asked: string[] = []
let reply: () => Response
const settle = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms))
const button = (name: string | RegExp) => screen.getByRole('button', { name })
const press = (name: string | RegExp) => fireEvent.click(button(name))
const picker = () => screen.getByRole('group', { name: 'GIFs' })
const searches = () => asked.filter((path) => !path.startsWith('share'))
const pictures = () => document.querySelectorAll('img[src^="https://static.klipy.com/"]')
const favourites = () => keptGifs.getState().favourites.map(({ gif }) => gif.id)

// Loaded once before the first case, which would wait for it by a clock that stands still.
beforeAll(() => Promise.all([import('./GifPicker'), import('./OwnGifRow'), import('../EmojiPicker')]))

beforeEach(() => {
  vi.useFakeTimers()
  forgetAnswers()
  resetKept()
  window.localStorage.clear()
  asked.length = 0
  reply = () => Response.json({ data: { data: [item('cat'), item('dog'), item('owl')], has_next: false } })
  vi.stubGlobal('fetch', (url: string) => {
    const { pathname, searchParams } = new URL(url, 'http://localhost')
    asked.push([...pathname.split('/').slice(5), searchParams.get('q') ?? ''].join(' ').trim())
    return Promise.resolve(reply())
  })
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
  act(() => setTalkPrefs({ gifs: 'show' }))
  window.localStorage.clear()
})

/** The chat of a table; `own` is what this browser's guest has. */
function open(
  own: { favourites?: FavouriteGif[]; used?: FavouriteGif[] } = {},
  line?: ChatGif,
  auth: AuthStore = createAuthStore({ api: offlineAccounts, initial: { status: 'unavailable' } }),
) {
  window.localStorage.setItem(keptKey(null), JSON.stringify(own))
  const sendGif = vi.fn((_gif: ChatGif) => true)
  const chat = line === undefined ? [] : [lineOf({ ...chatLine(1, '', seatedPerson(1, 'Bo')), gif: line })]
  renderTable({
    seats: 2,
    ui: (
      <AuthContext.Provider value={auth}>
        <ChatBox />
      </AuthContext.Provider>
    ),
    session: { sendGif },
    state: (state) => ({ ...state, gifKey: 'key', chat }),
  })
  return sendGif
}
async function openPicker() {
  press('Emoji and GIFs')
  await settle()
  press('GIF')
  await settle()
}

describe('the row over the emoji', () => {
  it('holds the last used and then the favourites, each once, and sends one with a press', async () => {
    const sendGif = open({ used: [kept('dog'), kept('cat')], favourites: [kept('owl'), kept('dog')] })
    press('Emoji and GIFs')
    await settle()
    const row = screen.getByRole('list', { name: 'Your GIFs' })
    const names = within(row)
      .getAllByRole('button')
      .map((each) => each.getAttribute('aria-label'))
    expect(names).toEqual(['Send The dog', 'Send The cat', 'Send The owl'])
    expect(searches()).toEqual([])
    press('Send The owl')
    expect(sendGif).toHaveBeenCalledExactlyOnceWith(kept('owl').gif)
    expect(screen.queryByRole('list', { name: 'Your GIFs' })).toBeNull()
    expect(keptGifs.getState().used[0]?.gif.id).toBe('owl')
    expect(asked).toEqual(['share owl'])
  })

  it('is not there before anything was kept or sent', async () => {
    open()
    press('Emoji and GIFs')
    await settle()
    expect(button('GIF')).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Your GIFs' })).toBeNull()
  })

  it('stays open with a GIF that did not go, which does not count as used', async () => {
    const sendGif = open({ favourites: [kept('cat')] })
    sendGif.mockReturnValue(false)
    press('Emoji and GIFs')
    await settle()
    press('Send The cat')
    expect(button('Send The cat')).toBeInTheDocument()
    expect(keptGifs.getState().used).toEqual([])
    expect(asked).toEqual([])
  })
})

describe('the star', () => {
  it('keeps a result and takes it back with the same press, and sends nothing', async () => {
    const sendGif = open()
    await openPicker()
    press('Add The dog to your favourites')
    expect(favourites()).toEqual(['dog'])
    expect(button('Remove The dog from your favourites')).toHaveAttribute('aria-pressed', 'true')
    press('Remove The dog from your favourites')
    expect(favourites()).toEqual([])
    expect(sendGif).not.toHaveBeenCalled()
    expect(picker()).toBeInTheDocument()
  })

  it.each<[string, TalkPrefs['gifs']]>([
    ['a picture', 'show'],
    ['a press', 'press'],
    ['words', 'never'],
  ])('keeps the GIF of a line shown as %s', (_name, gifs) => {
    act(() => setTalkPrefs({ gifs }))
    open({}, kept('cat').gif)
    press('Add The cat to your favourites')
    expect(keptGifs.getState().favourites).toEqual([{ gif: kept('cat').gif }])
    press('Remove The cat from your favourites')
    expect(favourites()).toEqual([])
  })

  it('leaves a favourite where it stands until the picker opens again', async () => {
    open({ favourites: [kept('cat'), kept('dog')] })
    await openPicker()
    press('Remove The cat from your favourites')
    expect(within(picker()).getByRole('button', { name: 'The cat' })).toBeInTheDocument()
    press('Add The cat to your favourites')
    press('Remove The dog from your favourites')
    press('Close the GIFs')
    press('Emoji and GIFs')
    await settle()
    expect(within(picker()).queryByRole('button', { name: 'The dog' })).toBeNull()
    expect(within(picker()).getByRole('button', { name: 'The cat' })).toBeInTheDocument()
  })
})

describe('the requests', () => {
  it('are none while own GIFs are there, until somebody asks for what is popular', async () => {
    open({ favourites: [kept('cat')], used: [kept('dog')] })
    await openPicker()
    await settle(5000)
    expect(searches()).toEqual([])
    const parts = within(picker()).getAllByRole('heading')
    expect(parts.map((each) => each.textContent)).toEqual(['Favourites', 'Last used'])
    press('Show what is popular')
    await settle()
    expect(searches()).toEqual(['trending'])
    expect(within(picker()).getByRole('region', { name: 'Popular' })).toBeInTheDocument()
  })

  it('go out for a search while the favourites of an account are still on their way', async () => {
    const never = new Promise<Response>(() => undefined)
    const ask = fetch
    vi.stubGlobal('fetch', (url: string) => (url.startsWith('/api/favourites') ? never : ask(url)))
    const ann = createAuthStore({
      api: offlineAccounts,
      initial: { status: 'signed-in', user: { id: 'ann', username: 'ann' } as UserView },
    })
    open({}, undefined, ann)
    await openPicker()
    await settle(5000)
    expect(searches(), 'nothing by itself before it is known whether there are favourites').toEqual([])
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'dog' } })
    await settle(REST_MS)
    expect(searches()).toEqual(['search dog'])
  })

  it('are one for the same words, however they are written and however often the picker opens', async () => {
    open()
    await openPicker()
    const type = async (value: string) => {
      fireEvent.change(screen.getByRole('searchbox'), { target: { value } })
      await settle(REST_MS)
    }
    for (const words of ['happy cat', 'dog', ' Happy  CAT ', '', 'dog']) await type(words)
    press('Close the GIFs')
    press('Emoji and GIFs')
    await settle(REST_MS)
    expect(searches()).toEqual(['trending', 'search happy cat', 'search dog'])
  })

  it('stop at the limit for a while, in plain words, while own GIFs go on', async () => {
    const sendGif = open({ favourites: [kept('cat')] })
    reply = () => new Response('', { status: 429 })
    await openPicker()
    const type = async (value: string) => {
      fireEvent.change(screen.getByRole('searchbox'), { target: { value } })
      await settle(REST_MS)
    }
    await type('the')
    expect(screen.getByText(/^KLIPY takes no more searches for now\./)).toBeInTheDocument()
    await type('the c')
    expect(searches()).toEqual(['search the'])
    press('Send The cat')
    expect(sendGif).toHaveBeenCalledOnce()
    expect(asked, 'the service is told nothing at the limit').toEqual(['search the'])
    reply = () => Response.json({ data: { data: [item('dog')], has_next: false } })
    await settle(QUIET_MS)
    press('Emoji and GIFs')
    await settle()
    await type('the c')
    expect(within(picker()).getByRole('button', { name: 'The dog' })).toBeInTheDocument()
  })
})

describe('the search', () => {
  it('finds own GIFs by name beside the results, which stay whole and in their order', async () => {
    open({ favourites: [kept('dog'), kept('fox')] })
    await openPicker()
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'DOG the' } })
    const names = (list: HTMLElement) =>
      within(list)
        .getAllByRole('button', { name: /^(Send )?The / })
        .map((each) => each.getAttribute('aria-label'))
    const own = () => names(within(picker()).getByRole('list', { name: 'Your GIFs' }))
    expect(own()).toEqual(['Send The dog'])
    expect(searches()).toEqual([])
    await settle(REST_MS)
    expect(own()).toEqual(['Send The dog'])
    expect(names(within(picker()).getByRole('region', { name: 'Results of KLIPY' }))).toEqual([
      'The cat',
      'The dog',
      'The owl',
    ])
  })

  it.each<[string, string[]]>([
    ['cat', ['cat', 'fat-cat']],
    ['FAT  cat', ['fat-cat']],
    ['bird', []],
  ])('"%s" names %o', (words, expected) => {
    const all = ['cat', 'fat-cat', 'dog'].map(kept)
    expect(namedGifs(all, words).map(({ gif }) => gif.id)).toEqual(expected)
  })
})

describe('a picture that does not come', () => {
  const fail = (id: string) =>
    fireEvent.error(must(document.querySelector(`[data-slot="gif-picker"] img[src*="/${id}-xs"]`)))

  it('shows its GIF as gone, not to be sent, and lets it be taken away', async () => {
    const sendGif = open({ favourites: [kept('cat'), kept('dog')], used: [kept('cat')] })
    await openPicker()
    fail('cat')
    fireEvent.click(button('The cat: gone'))
    expect(sendGif).not.toHaveBeenCalled()
    press('Take The cat away')
    expect(screen.queryByText(/The cat/)).toBeNull()
    expect(favourites()).toEqual(['dog'])
    expect(keptGifs.getState().used).toEqual([])
  })

  it('calls none gone where every picture is kept from this browser', async () => {
    const sendGif = open({ favourites: [kept('cat'), kept('dog')] })
    await openPicker()
    fail('cat')
    fail('dog')
    expect(screen.queryByText(/^Gone/)).toBeNull()
    expect(screen.getByText('The pictures of KLIPY cannot be loaded here.')).toBeInTheDocument()
    press('The dog')
    expect(sendGif).toHaveBeenCalledOnce()
  })
})

describe('who wants no GIF at once', () => {
  const stillness = () =>
    vi.stubGlobal('matchMedia', (query: string) => ({
      matches: query.includes('reduced-motion'),
      addEventListener() {},
      removeEventListener() {},
    }))

  it.each<[string, TalkPrefs['gifs'], boolean]>([
    ['on a press', 'press', false],
    ['without motion', 'show', true],
  ])('%s: names in the row and in the picker, pictures after a press', async (_name, gifs, still) => {
    if (still) stillness()
    act(() => setTalkPrefs({ gifs }))
    open({ favourites: [kept('cat')] })
    press('Emoji and GIFs')
    await settle()
    expect(button('Send The cat')).toHaveTextContent('The cat')
    press('GIF')
    await settle()
    expect(pictures()).toHaveLength(0)
    press('Show the pictures')
    expect(pictures()).toHaveLength(1)
  })

  it('never: names alone, nothing asked by itself, and the service is not told what was sent', async () => {
    act(() => setTalkPrefs({ gifs: 'never' }))
    const sendGif = open()
    await openPicker()
    expect(asked).toEqual([])
    press('Show what is popular')
    await settle()
    expect(pictures()).toHaveLength(0)
    expect(screen.queryByRole('button', { name: 'Show the pictures' })).toBeNull()
    press('The cat')
    expect(sendGif).toHaveBeenCalledOnce()
    expect(asked).toEqual(['trending'])
  })
})

describe('the keyboard', () => {
  it('starts in the search, and Escape closes the picker alone and goes back to the box', async () => {
    open({ favourites: [kept('cat')] })
    await openPicker()
    const search = screen.getByRole('searchbox')
    expect(search).toHaveFocus()
    expect(fireEvent.keyDown(search, { key: 'Escape' })).toBe(false)
    expect(screen.queryByRole('group', { name: 'GIFs' })).toBeNull()
    expect(screen.getByRole('textbox', { name: 'Message to the table' })).toHaveFocus()
  })
})
