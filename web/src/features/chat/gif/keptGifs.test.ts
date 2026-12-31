//! Goal: favourites are the account's on the server and a guest's in this browser, the last used stay in this browser and apart for each account, a change shows at once, reaches the server in order and goes back with a reason when it is refused, and nothing off the service's own host is ever read back.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { FavouriteGif } from '@/protocol/generated'
import {
  forgetUsed,
  keptGifs,
  keptKey,
  MOST_FAVOURITES,
  MOST_USED,
  noteUsed,
  openKept,
  resetKept,
  toggleFavourite,
} from './keptGifs'

const gif = (id: string): FavouriteGif => ({
  gif: { id, title: `The ${id}`, url: `https://static.klipy.com/${id}.webp`, width: 300, height: 200 },
  small: `https://static.klipy.com/${id}-xs.webp`,
})
const ids = (gifs: readonly FavouriteGif[]) => gifs.map((each) => each.gif.id)
const favourites = () => ids(keptGifs.getState().favourites)
const used = () => ids(keptGifs.getState().used)

const asked: string[] = []
let held: FavouriteGif[]
let answer: (method: string) => Response | null
/** Lets every answer on its way arrive. */
const settle = () => new Promise((done) => setTimeout(done, 0))

beforeEach(() => {
  resetKept()
  window.localStorage.clear()
  asked.length = 0
  held = []
  answer = () => null
  vi.stubGlobal('fetch', async (url: string, init: RequestInit = {}) => {
    const method = init.method ?? 'GET'
    const body = typeof init.body === 'string' ? (JSON.parse(init.body) as FavouriteGif) : null
    asked.push(`${method} ${body?.gif.id ?? url.split('/').at(-1)}`)
    return (
      answer(method) ??
      (method === 'GET' ? Response.json({ gifs: held }) : new Response(null, { status: 204 }))
    )
  })
})
afterEach(() => {
  vi.unstubAllGlobals()
  window.localStorage.clear()
  resetKept()
})

describe('a guest', () => {
  it('keeps favourites in this browser and asks the server nothing', async () => {
    openKept(null)
    for (const id of ['cat', 'dog', 'owl', 'dog']) toggleFavourite(gif(id))
    expect(favourites()).toEqual(['owl', 'cat'])
    resetKept()
    openKept(null)
    expect(keptGifs.getState().favourites).toEqual([gif('owl'), gif('cat')])
    await settle()
    expect(asked).toEqual([])
  })

  it('starts from what another tab kept meanwhile', () => {
    openKept(null)
    window.localStorage.setItem(keptKey(null), JSON.stringify({ favourites: [gif('cat')], used: [] }))
    toggleFavourite(gif('dog'))
    expect(favourites()).toEqual(['dog', 'cat'])
  })

  it.each<[string, string]>([
    ['no JSON', '{'],
    ['nothing', 'null'],
    ['a list', '[]'],
    ['no lists', '{"favourites":7,"used":"x"}'],
    [
      'GIFs from elsewhere',
      JSON.stringify({ favourites: [{ gif: { ...gif('a').gif, url: 'https://example.com/a.gif' } }] }),
    ],
    ['GIFs without a size', JSON.stringify({ used: [{ gif: { ...gif('a').gif, width: 0 } }, null, 3] })],
  ])('reads %s in the storage as none', (_name, text) => {
    window.localStorage.setItem(keptKey(null), text)
    openKept(null)
    expect(keptGifs.getState()).toMatchObject({ favourites: [], used: [], status: 'ready' })
  })

  it('drops a small address from elsewhere and keeps the GIF', () => {
    window.localStorage.setItem(
      keptKey(null),
      JSON.stringify({ favourites: [{ ...gif('cat'), small: 'https://example.com/a.gif' }] }),
    )
    openKept(null)
    expect(keptGifs.getState().favourites).toEqual([{ gif: gif('cat').gif }])
  })

  it('is told when no more fit, and takes one back all the same', () => {
    const full = Array.from({ length: MOST_FAVOURITES }, (_, n) => gif(`g${n}`))
    window.localStorage.setItem(keptKey(null), JSON.stringify({ favourites: full }))
    openKept(null)
    toggleFavourite(gif('cat'))
    expect(keptGifs.getState().problem).toMatch(/^You keep 200 GIFs/)
    expect(favourites()).toHaveLength(MOST_FAVOURITES)
    toggleFavourite(gif('g0'))
    toggleFavourite(gif('cat'))
    expect(keptGifs.getState().problem).toBeNull()
    expect(favourites()[0]).toBe('cat')
  })
})

describe('an account', () => {
  it('has its favourites from the server, asked for once while they are fresh', async () => {
    held = [gif('cat')]
    openKept('ann')
    expect(keptGifs.getState().status).toBe('loading')
    await settle()
    expect(favourites()).toEqual(['cat'])
    openKept('ann')
    expect(asked).toEqual(['GET gifs'])
  })

  it('shows a change at once, sends the changes in order and writes none of them into the browser', async () => {
    openKept('ann')
    await settle()
    for (const id of ['cat', 'a/b', 'cat']) toggleFavourite(gif(id))
    expect(favourites()).toEqual(['a/b'])
    await settle()
    expect(asked).toEqual(['GET gifs', 'PUT cat', 'PUT a/b', 'DELETE cat'])
    noteUsed(gif('cat'))
    expect(window.localStorage.getItem(keptKey('ann'))).not.toContain('favourites')
  })

  it.each<[string, () => Response, RegExp]>([
    [
      'the cap',
      () => Response.json({ error: 'gif_limit', message: '' }, { status: 409 }),
      /^You keep 200 GIFs/,
    ],
    [
      'too many changes',
      () => Response.json({ error: 'rate_limited', message: '' }, { status: 429 }),
      /wait a moment/,
    ],
    [
      'a session that ended',
      () => Response.json({ error: 'unauthenticated', message: '' }, { status: 401 }),
      /Sign in again/,
    ],
    ['no answer', () => new Response('', { status: 502 }), /cannot be reached/],
  ])('goes back to what it was after %s', async (_name, wrong, words) => {
    held = [gif('cat'), gif('dog'), gif('owl')]
    openKept('ann')
    await settle()
    answer = (method) => (method === 'GET' ? null : wrong())
    toggleFavourite(gif('new'))
    await settle()
    expect(favourites()).toEqual(['cat', 'dog', 'owl'])
    expect(keptGifs.getState().problem).toMatch(words)
    toggleFavourite(gif('dog'))
    await settle()
    expect(favourites()).toEqual(['cat', 'dog', 'owl'])
  })

  it('keeps a star given while the list was on its way', async () => {
    held = [gif('cat')]
    openKept('ann')
    toggleFavourite(gif('dog'))
    held = [gif('dog'), gif('cat')]
    await settle()
    await settle()
    expect(keptGifs.getState().status).toBe('ready')
    expect(favourites()).toEqual(['dog', 'cat'])
  })

  it('says when the list cannot be had, and asks again at the next opening', async () => {
    answer = () => new Response('', { status: 503 })
    openKept('ann')
    await settle()
    expect(keptGifs.getState().status).toBe('failed')
    answer = () => null
    held = [gif('cat')]
    openKept('ann')
    await settle()
    expect(keptGifs.getState()).toMatchObject({ status: 'ready', favourites: [gif('cat')] })
  })
})

describe('the last used', () => {
  it('stand newest first, each once, and no more than fit', () => {
    openKept(null)
    for (let n = 0; n < MOST_USED + 3; n += 1) noteUsed(gif(`g${n}`))
    noteUsed(gif('g5'))
    expect(used()).toHaveLength(MOST_USED)
    expect(used().slice(0, 2)).toEqual(['g5', `g${MOST_USED + 2}`])
    forgetUsed('g5')
    expect(used()).not.toContain('g5')
  })

  it('are apart for each account and for a guest', async () => {
    for (const owner of [null, 'ann', 'bob']) {
      openKept(owner)
      expect(used()).toEqual([])
      noteUsed(gif(`of-${owner}`))
    }
    openKept('ann')
    expect(used()).toEqual(['of-ann'])
    await settle()
    expect(asked.filter((each) => !each.startsWith('GET'))).toEqual([])
  })

  it('hold for the page in a browser that keeps nothing', () => {
    const refuse = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('full')
    })
    openKept(null)
    noteUsed(gif('cat'))
    toggleFavourite(gif('dog'))
    openKept(null)
    expect(used()).toEqual(['cat'])
    expect(favourites()).toEqual(['dog'])
    refuse.mockRestore()
  })
})
