/// <reference lib="dom" />
import type { Plugin, Rolldown } from 'vite'

/** A page whose address the script of the build knows: the start of its path, its route file and the requests it opens with. */
interface PreloadedPage {
  /** The start of the page's address; the first page that matches is it. A lone `/` matches the first page alone. */
  path: string
  route: string
  /** Modules the page draws with once the server has answered, one after the other. */
  then?: string[]
  /** Modules of the page a player goes to from here, asked for once this one stands and the connection is good. */
  ahead?: string[]
  /** What the page asks the server first, each with the `crossorigin` its client's request matches, else it asks twice. */
  fetches: Record<string, '' | 'use-credentials'>
}

const ME = { '/api/auth/me': 'use-credentials' } as const
const GAME = 'src/routes/game.$gameId.tsx'
const TABLE = ['src/features/table/GameTable.tsx', 'src/features/table/laterParts.ts']

/** The pages a visit starts on: a seat link, a game to watch, a replay and Play. */
const PAGES: readonly PreloadedPage[] = [
  { path: '/game/', route: GAME, then: TABLE, fetches: ME },
  { path: '/watch/', route: 'src/routes/watch.$gameId.tsx', then: TABLE, fetches: ME },
  { path: '/replay/', route: 'src/routes/replay.$gameId.tsx', fetches: ME },
  {
    path: '/',
    route: 'src/routes/index.tsx',
    ahead: [GAME, ...TABLE],
    fetches: { ...ME, '/api/lobbies': '' },
  },
]

type Bundle = Rolldown.OutputBundle

/** The files `chunk` needs before it runs, itself first, less those in `held`: its scripts, then its styles. */
function filesOf(bundle: Bundle, chunk: Rolldown.OutputChunk, held: ReadonlySet<string>): string[] {
  const scripts = new Set<string>()
  const styles = new Set<string>()
  const waiting = [chunk]
  for (let next = waiting.shift(); next !== undefined; next = waiting.shift()) {
    if (scripts.has(next.fileName) || held.has(next.fileName)) continue
    scripts.add(next.fileName)
    const css = (next as { viteMetadata?: { importedCss: Set<string> } }).viteMetadata?.importedCss ?? []
    for (const style of css) if (!held.has(style)) styles.add(style)
    for (const name of next.imports) {
      const found = bundle[name]
      if (found?.type === 'chunk') waiting.push(found)
    }
  }
  return [...styles, ...scripts]
}

/** The chunk that loads the code of `source` apart: the split part of a route, or the one that holds the module. */
function chunkOf(bundle: Bundle, source: string): Rolldown.OutputChunk {
  const chunks = Object.values(bundle).filter((one) => one.type === 'chunk')
  const found =
    chunks.find((one) => one.facadeModuleId?.includes(`/${source}?tsr-split=component`)) ??
    chunks.find((one) => one.moduleIds.some((id) => id.endsWith(`/${source}`)))
  if (found === undefined) throw new Error(`the build has no chunk of ${source} to preload`)
  return found
}

/** A page as the script gets it: its path, the numbers of its files, of those that come after them and of those ahead, and its requests. */
type Asked = [path: string, files: string, then: string[], ahead: string[], fetches: Record<string, string>]

/** Runs in the page: asks for the files of the page this address opens. Written out into the page as it stands here. */
function ask(pages: Asked[], names: string[]): void {
  const at = location.pathname
  const page = pages.find(([path]) => (path === '/' ? at === path : at.startsWith(path)))
  if (page === undefined) return
  const link = (attributes: Record<string, string>): HTMLLinkElement => {
    const element = document.createElement('link')
    element.setAttribute('crossorigin', '')
    for (const name of Object.keys(attributes)) element.setAttribute(name, attributes[name] ?? '')
    document.head.append(element)
    return element
  }
  const files = (numbers: string): HTMLLinkElement[] =>
    numbers.split(' ').map((index) => {
      const href = `/assets/${names[Number(index)] ?? ''}`
      return link(
        href.endsWith('.css') ? { rel: 'preload', as: 'style', href } : { rel: 'modulepreload', href },
      )
    })
  const stages = [page[1], ...page[2], ...page[3]]
  const own = 1 + page[2].length
  const start = (at: number): void => {
    const stage = stages[at]
    // Empty when what came before already holds the module.
    if (stage === undefined || stage === '') return
    const asked = files(stage)
    let waiting = asked.length
    for (const file of asked)
      // The table starts while the page's last file is on its way, so the connection never rests; its parts share
      // the connection with nothing the table waits for.
      file.onload = file.onerror = () => {
        waiting -= 1
        if (waiting !== (at === 0 && own > 1 ? 1 : 0)) return
        if (at + 1 === own) whenStanding(() => start(at + 1))
        else start(at + 1)
      }
  }
  // Not on a connection that is slow or counted, as with pictures (`mayPrefetch`).
  const whenStanding = (task: () => void): void => {
    const { connection } = navigator as { connection?: { saveData?: boolean; effectiveType?: string } }
    if (connection?.saveData || /2g/.test(connection?.effectiveType ?? '')) return
    const idle = (): void => {
      if ('requestIdleCallback' in window) window.requestIdleCallback(task)
      else setTimeout(task, 1000)
    }
    if (document.readyState === 'complete') idle()
    else window.addEventListener('load', idle)
  }
  start(0)
  for (const href of Object.keys(page[4]))
    link({ rel: 'preload', as: 'fetch', href, crossorigin: page[4][href] ?? '' })
}

/**
 * Asks for the code of the page a visit starts on from the page itself. The entry finds out which page that is only
 * once it has loaded and run, a round trip and a parse later; the address says it at once. The table waits for the code
 * that opens the socket: on one slow connection they would share it, and the game would be heard of later.
 */
export function preloadPages(): Plugin {
  return {
    name: 'preload-pages',
    apply: 'build',
    transformIndexHtml: {
      order: 'post',
      handler(html, { bundle, chunk }) {
        if (bundle === undefined || chunk === undefined) return html
        const names: string[] = []
        const numbered = (files: string[]): string =>
          files
            .map((file) => {
              const name = file.replace(/^assets\//, '')
              return names.includes(name) ? names.indexOf(name) : names.push(name) - 1
            })
            .join(' ')
        const pages = PAGES.map(({ path, route, then = [], ahead = [], fetches }): Asked => {
          const asked = new Set<string>()
          const fresh = (chunks: Rolldown.OutputChunk[]): string => {
            const files = chunks
              .flatMap((one) => filesOf(bundle, one, asked))
              .filter((file) => !asked.has(file))
            for (const file of files) asked.add(file)
            return numbered([...new Set(files)])
          }
          const first = fresh([chunk, chunkOf(bundle, route)])
          const each = (modules: string[]) => modules.map((module) => fresh([chunkOf(bundle, module)]))
          return [path, first, each(then), each(ahead), fetches]
        })
        const script = `<script>;(${ask.toString()})(${JSON.stringify(pages)},${JSON.stringify(names)})</script>`
        // Before the stylesheet: a script after one waits until it is in.
        const first = html.search(/<(?:script type="module"|link rel="(?:modulepreload|stylesheet)")/)
        if (first < 0) throw new Error('the page has no entry to preload beside')
        return html.slice(0, first) + script + '\n    ' + html.slice(first)
      },
    },
  }
}
