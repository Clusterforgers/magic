// Goal: the production build keeps every page's code in its own chunk and each chunk within its gzip budget (so a heavy import that lands in the wrong place fails here), a first visit to Play and to a table loads few files within a budget of its own, asked for by the page itself before the entry has run, and the build preloads the font and writes a gzip twin of every text file.
import { execFile } from 'node:child_process'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { gunzipSync, gzipSync } from 'node:zlib'
import { afterAll, describe, expect, it } from 'vitest'

const run = promisify(execFile)
const webRoot = join(import.meta.dirname, '..')
const vite = join(webRoot, 'node_modules/vite/bin/vite.js')
let out = ''

/** The gzip size in kB of every script of a fresh production build, by file name without its hash. */
async function chunks(): Promise<Map<string, number>> {
  out = await mkdtemp(join(tmpdir(), 'bundle-budget-'))
  await run(process.execPath, [vite, 'build', '--outDir', out, '--emptyOutDir', '--logLevel', 'error'], {
    cwd: webRoot,
    env: { ...process.env, NODE_ENV: 'production' },
  })
  const sizes = new Map<string, number>()
  for (const name of await readdir(join(out, 'assets'))) {
    if (!name.endsWith('.js')) continue
    const code = await readFile(join(out, 'assets', name))
    sizes.set(name.replace(/-[\w-]{8}\.js$/, ''), gzipSync(code).length / 1024)
  }
  return sizes
}

/** The gzip budget in kB of a chunk: about a tenth above its size when it was set. */
const BUDGETS: Readonly<Record<string, number>> = {
  // React and the router, and the frame around every page.
  vendor: 98,
  app: 110,
  // What the game, watch and replay pages share.
  table: 215,
  cards: 40,
  // What the table loads right behind itself.
  words: 39,
  telling: 23,
  later: 105,
}
const budgetOf = (chunk: string): number => BUDGETS[chunk] ?? 40

/**
 * What a first visit may load before the page stands, in kB of gzipped script and in files, the names of what the table
 * loads right behind itself, and what Play loads ahead for the game a player goes to next.
 */
const VISITS = [
  { address: '/', kB: 250, files: 18, opens: [], behind: [], ahead: ['table', 'telling', 'later'] },
  {
    address: '/game/1',
    kB: 535,
    files: 12,
    opens: ['table'],
    behind: ['later', 'telling', 'words'],
    ahead: [],
  },
  {
    address: '/watch/1',
    kB: 535,
    files: 12,
    opens: ['table'],
    behind: ['later', 'telling', 'words'],
    ahead: [],
  },
]

/**
 * What the built page asks for at `address` before any script of the app has run: the scripts it asks for at once, then
 * those it asks for as the ones before them come in, and its requests. The connection is of type `effectiveType`.
 */
async function askedFor(
  address: string,
  effectiveType = '4g',
): Promise<{ stages: string[][]; fetches: string[] }> {
  const page = new DOMParser().parseFromString(await readFile(join(out, 'index.html'), 'utf8'), 'text/html')
  const script = [...page.querySelectorAll('script:not([src])')].find((one) =>
    one.textContent.includes('modulepreload'),
  )
  const idle = { requestIdleCallback: (task: () => void) => task(), addEventListener: () => undefined }
  Object.defineProperty(page, 'readyState', { value: 'complete' })
  // The script runs as the browser runs it, with an address and a page of its own.
  new Function('location', 'document', 'navigator', 'window', script?.textContent ?? '')(
    { pathname: address },
    page,
    { connection: { effectiveType } },
    idle,
  )
  const hrefs = (selector: string) =>
    [...page.head.querySelectorAll(selector)].map(
      (one) => one.getAttribute('href') ?? one.getAttribute('src') ?? '',
    )
  const stages: string[][] = []
  const known = new Set<string>()
  const loaded = new Set<Element>()
  for (;;) {
    const names = hrefs('script[src], link[rel="modulepreload"]').map((href) => href.replace('/assets/', ''))
    const fresh = [...new Set(names)].filter((name) => !known.has(name))
    if (fresh.length === 0) break
    stages.push(fresh)
    for (const name of fresh) known.add(name)
    for (const link of [...page.head.querySelectorAll('link')].filter((one) => !loaded.has(one))) {
      loaded.add(link)
      link.dispatchEvent(new Event('load'))
    }
  }
  return { stages, fetches: hrefs('link[as="fetch"]') }
}

/** Every script `files` import, themselves included, as the browser follows them. */
async function closureOf(files: readonly string[]): Promise<Set<string>> {
  const all = new Set(files)
  for (const file of all) {
    const code = await readFile(join(out, 'assets', file), 'utf8')
    for (const [, name] of code.matchAll(/(?:from|import)\s*["']\.\/([^"']+\.js)["']/g))
      if (name !== undefined) all.add(name)
  }
  return all
}

afterAll(async () => {
  if (out !== '') await rm(out, { recursive: true, force: true })
})

describe('the production build', () => {
  const built = chunks()

  it('splits the code per page: the decks, builder, play, game and watch pages each have a chunk of their own, the table one they share', async () => {
    const names = [...(await built).keys()]
    for (const page of [
      'vendor',
      'decks',
      'decks_._deckId',
      'new',
      'game._gameId',
      'watch._gameId',
      'game',
      'table',
    ])
      expect(names).toContain(page)
  }, 90_000)

  it('preloads the Latin font from the page, and the font it names is in the build', async () => {
    await built
    const page = await readFile(join(out, 'index.html'), 'utf8')
    const href =
      /<link rel="preload" href="\/(assets\/geist-latin-wght-normal-[\w-]+\.woff2)" as="font"/.exec(page)?.[1]
    expect(href).toBeDefined()
    const assets = await readdir(join(out, 'assets'))
    expect(assets.map((name) => `assets/${name}`)).toContain(href)
  }, 90_000)

  it('writes a gzip twin of every script, stylesheet and the page that unpacks to the same bytes, for nginx to send as it is', async () => {
    await built
    const files = [
      'index.html',
      ...(await readdir(join(out, 'assets')))
        .filter((name) => /\.(js|css)$/.test(name))
        .map((name) => join('assets', name)),
    ]
    for (const file of files) {
      const twin = gunzipSync(await readFile(join(out, `${file}.gz`)))
      expect(twin.equals(await readFile(join(out, file))), file).toBe(true)
    }
  }, 90_000)

  it.each(VISITS)(
    'asks at $address for every file its page needs, within its budget',
    async (visit) => {
      const sizes = await built
      const plain = (name: string) => name.replace(/-[\w-]{8}\.js$/, '')
      const { stages, fetches } = await askedFor(visit.address)
      expect(fetches).toContain('/api/auth/me')
      // Nothing is found only once another file has loaded.
      for (const upTo of stages.keys()) {
        const all = stages.slice(0, upTo + 1).flat()
        expect([...(await closureOf(all))].toSorted()).toEqual(all.toSorted())
      }
      // The table comes after what opens the socket, and what it does not show at once comes after the table.
      const [first = [], ...rest] = stages.map((stage) => stage.map(plain))
      const opening = [...first, ...(visit.opens.length > 0 ? (rest.shift() ?? []) : [])]
      expect(first).not.toContain('table')
      expect(opening).toEqual(expect.arrayContaining(visit.opens))
      if (visit.behind.length > 0) expect(rest.shift()?.toSorted()).toEqual(visit.behind)
      expect(rest.flat()).toEqual(expect.arrayContaining(visit.ahead))
      expect(rest.length === 0).toBe(visit.ahead.length === 0)
      expect(opening.length).toBeLessThanOrEqual(visit.files)
      expect(opening.reduce((sum, name) => sum + (sizes.get(name) ?? 0), 0)).toBeLessThanOrEqual(visit.kB)
    },
    90_000,
  )

  it.each(['2g', 'slow-2g'])(
    'loads nothing ahead of need on a connection of %s',
    async (type) => {
      await built
      expect((await askedFor('/', type)).stages).toHaveLength(1)
    },
    90_000,
  )

  it('asks for no page at an address it does not know', async () => {
    await built
    const { stages, fetches } = await askedFor('/settings')
    expect(fetches).toEqual([])
    expect(stages).toHaveLength(1)
    expect(stages.flat().length).toBeLessThanOrEqual(5)
  }, 90_000)

  it('keeps each chunk within its gzip budget', async () => {
    const over = [...(await built)]
      .filter(([name, size]) => size > budgetOf(name))
      .map(([name, size]) => `${name}: ${size.toFixed(1)} kB > ${budgetOf(name)} kB`)
    expect(over).toEqual([])
  }, 90_000)
})
