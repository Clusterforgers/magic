import path from 'node:path'
import type { Rolldown } from 'vite'

type Group = Rolldown.CodeSplittingGroup
type Context = Parameters<Extract<Group['name'], (...given: never) => unknown>>[1]

/** The libraries every page loads, kept in the `vendor` chunk. */
const VENDOR =
  /node_modules\/(?:\.pnpm\/[^/]+\/node_modules\/)?(?:react|react-dom|scheduler|@tanstack\/(?:react-router|router-core|history|store|react-store))\//

const ENTRY = path.join(import.meta.dirname, 'src/main.tsx')
/** The code of a page: the part of its route file that the router loads apart. */
const PAGE = /\/src\/routes\/[^?]+\?tsr-split=component/
const PLAY = /\/src\/routes\/index\.tsx\?/
const GAME = /\/src\/routes\/(?:game|watch)\.\$gameId\.tsx\?/
const REPLAY = /\/src\/routes\/replay\.\$gameId\.tsx\?/
/** Pages that draw the table, so what they share with it is the table's. */
const AT_TABLE = /\/src\/routes\/(?:game|watch|replay)\.\$gameId\.tsx\?|\/src\/routes\/dev\./
const TABLE = /\/src\/features\/table\/GameTable\.tsx$/
/** What the table loads right behind itself. */
const LATER = /\/src\/features\/table\/laterParts\.ts$/

/** What starts a quick game, which every page with a deck loads whole. */
const QUICK_PLAY = /\/src\/features\/quickplay\//

/** What only the pages of the dev server run: a build leaves their code out, though the route files still name it. */
const DEV_ONLY = /\/src\/features\/[^?]*(?:\/dev\/|\/devSearch\.ts)/

/** Every module that loads when `roots` do; with `later`, also what they load on demand. */
function loadedWith(roots: readonly string[], context: Context, later = false): Set<string> {
  const found = new Set(roots)
  // A set visits what is added while it is walked.
  for (const id of found) {
    const module = context.getModuleInfo(id)
    for (const next of module?.importedIds ?? []) if (!DEV_ONLY.test(next)) found.add(next)
    if (later) for (const next of module?.dynamicallyImportedIds ?? []) found.add(next)
  }
  return found
}

/** The chunk of every module that several pages, or the table and its parts, load; by module id. */
function assign(context: Context): Map<string, string> {
  const ids = [...loadedWith([ENTRY], context, true)]
  const from = (test: RegExp) =>
    loadedWith(
      ids.filter((id) => test.test(id)),
      context,
    )
  const app = loadedWith([ENTRY], context)
  const [play, game, table, later] = [PLAY, GAME, TABLE, LATER].map(from) as [
    Set<string>,
    Set<string>,
    Set<string>,
    Set<string>,
  ]
  const elsewhere = loadedWith(
    ids.filter((id) => PAGE.test(id) && !AT_TABLE.test(id)),
    context,
  )
  const replay = from(REPLAY)
  const chunks = new Map<string, string>()
  for (const id of ids) {
    const played = game.has(id) || table.has(id)
    if (VENDOR.test(id)) chunks.set(id, 'vendor')
    else if (id === ENTRY) continue
    else if (app.has(id)) chunks.set(id, 'app')
    else if (!played && later.has(id) && !play.has(id)) {
      // A replay words the events itself, so it needs those words and nothing else the table loads later.
      if (elsewhere.has(id)) chunks.set(id, 'words')
      else chunks.set(id, replay.has(id) ? 'telling' : 'later')
    } else if (!played && play.has(id) && QUICK_PLAY.test(id)) chunks.set(id, 'quickplay')
    else if ((!played && !later.has(id)) || PAGE.test(id)) continue
    else if (play.has(id)) chunks.set(id, 'common')
    else if (elsewhere.has(id)) chunks.set(id, game.has(id) ? 'kit' : 'cards')
    else chunks.set(id, game.has(id) ? 'game' : 'table')
  }
  return chunks
}

/** The chunks in the order they need each other: each holds code its own modules or a later chunk's need. */
const ORDER = [
  'vendor',
  'app',
  'common',
  'kit',
  'cards',
  'words',
  'game',
  'table',
  'telling',
  'later',
  'quickplay',
]

/**
 * Which modules go together. Left to itself the build makes a file of every set of pages that shares something, a
 * hundred for a visit to the table. Here what a visit loads together is one chunk: `vendor` (React and the router, whose
 * name survives a release) and `app` on every page, `common` for Play and a game, `kit` and `cards` for what other pages
 * share with a game and with the table, `game` and `table` for themselves, `words`, `telling`
 * and `later` for what the table loads right behind it: shared with other pages, with a replay and not at all, `quickplay` for the play button of a deck. What a page needs stands in its own chunk or
 * an earlier one of these, so no page loads the table for a button. Everything else is split page by page.
 */
export function chunkGroups(): Group[] {
  let chunks: Map<string, string> | null = null
  const chunkOf = (id: string, context: Context) => (chunks ??= assign(context)).get(id)
  // A chunk takes what its modules import along, so an earlier one takes its own first.
  return ORDER.map((name, at) => ({
    name: (id, context) => (chunkOf(id, context) === name ? name : null),
    priority: ORDER.length - at,
  }))
}
