/** Goal: a later part of a page's code that does not come is tried again while the connection is gone or the server still serves this page (three times at most), and stays open while a newer page is taken; that page is taken at once from a page with nothing half done, only after the answer, the deck or the typed line from one that has, and never twice in a row. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type * as NewPage from './newPage'

const page = (entry: string): string =>
  `<head><script>1</script><script type="module" crossorigin src="${entry}"></script></head>`

/** What the server answers for the page: its entry, or null for no connection. */
let served: string | null = '/assets/index-old.js'
let lib: typeof NewPage

beforeEach(async () => {
  vi.useFakeTimers()
  vi.resetModules()
  window.sessionStorage.clear()
  served = '/assets/index-old.js'
  document.body.innerHTML = page('/assets/index-old.js')
  vi.stubGlobal('fetch', () =>
    served === null
      ? Promise.reject(new TypeError('offline'))
      : Promise.resolve(new Response(page(served), { status: 200 })),
  )
  lib = await import('./newPage')
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  document.body.innerHTML = ''
})

/** A load that fails `times` times and then comes, how often it was asked for, and what became of it. */
function loading(times: number, reload = vi.fn<() => void>()) {
  let asked = 0
  let end = 'open'
  lib
    .comeThrough(() => {
      asked += 1
      return asked <= times ? Promise.reject(new Error('404')) : Promise.resolve('code')
    }, reload)
    .then(
      (code) => (end = code),
      () => (end = 'failed'),
    )
  return { reload, asked: () => asked, end: () => end }
}

const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms)

describe('code that does not come', () => {
  it.each([
    ['at once', 0, 'code', 1],
    ['at the second try', 1, 'code', 2],
    ['at the last try', 2, 'code', 3],
    ['never', 99, 'failed', 3],
  ])('from the page still served, %s', async (_, times, end, asked) => {
    const load = loading(times)
    await wait(60_000)
    expect([load.end(), load.asked()]).toEqual([end, asked])
    expect(load.reload).not.toHaveBeenCalled()
  })

  it('while the connection is gone is waited for as long as it takes', async () => {
    served = null
    const load = loading(20)
    await wait(20 * lib.RETRY_MS - 1)
    expect(load.end()).toBe('open')
    await wait(1)
    expect(load.end()).toBe('code')
  })

  it('from a page a release replaced takes the new page, once for all that waits', async () => {
    served = '/assets/index-new.js'
    const reload = vi.fn<() => void>()
    const loads = [loading(99, reload), loading(99, reload)]
    await wait(5000)
    expect(reload).toHaveBeenCalledTimes(1)
    expect(loads.map((load) => load.end())).toEqual(['open', 'open'])
  })

  it('does not take the same page twice in a row: servers of a release in progress may alternate', async () => {
    served = '/assets/index-new.js'
    loading(99)
    await wait(100)
    vi.resetModules()
    lib = await import('./newPage')
    const after = loading(2)
    await wait(2 * lib.RETRY_MS)
    expect(after.reload).not.toHaveBeenCalled()
    expect(after.end()).toBe('code')
  })
})

describe('a page the server speaks another protocol than', () => {
  it.each([
    ['/assets/index-old.js', 0],
    ['/assets/index-new.js', 1],
    [null, 0],
  ])('served %s is loaded anew %d times', async (entry, times) => {
    served = entry
    const reload = vi.fn<() => void>()
    void lib.takeNewerPage(reload)
    await wait(5000)
    expect(reload).toHaveBeenCalledTimes(times)
  })
})

describe('a page with something half done', () => {
  it.each([
    [
      'an answer',
      () => {
        let half = true
        lib.holdPage(() => half)
        return () => (half = false)
      },
    ],
    ['a deck', () => lib.holdPage(() => true)],
    ...['<textarea>', '<input>', '<input type="text">', '<input type="search">'].map(
      (tag) =>
        [
          tag,
          () => {
            document.body.insertAdjacentHTML('beforeend', tag)
            const field = document.body.lastElementChild as HTMLInputElement
            field.value = 'well pl'
            return () => (field.value = '')
          },
        ] as const,
    ),
  ] as ReadonlyArray<readonly [string, () => () => unknown]>)(
    '%s: the new page waits for it',
    async (_, begin) => {
      const finish = begin()
      served = '/assets/index-new.js'
      const load = loading(99)
      await wait(60_000)
      expect(load.reload).not.toHaveBeenCalled()
      finish()
      await wait(lib.RETRY_MS)
      expect(load.reload).toHaveBeenCalledTimes(1)
    },
  )
})

describe('the entry of a page', () => {
  it.each([
    [page('/assets/index-a.js'), '/assets/index-a.js'],
    ['<script type="module" src="/src/main.tsx"></script>', '/src/main.tsx'],
    ['<script src="/plain.js"></script>', null],
    ['Bad gateway', null],
  ])('%s', (html, entry) => {
    expect(lib.entryOf(html)).toBe(entry)
  })
})
