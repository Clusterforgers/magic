// Goal: the production build contains nothing of the dev table, dev deal page, dev lobby, dev precons, dev unvalidated, dev read, dev decks, dev Play, dev games, dev replay and dev builder fixtures (their marker text, card names and seat names are in no output file, so no dev page's search parser brings its fixture into the entry), while a build with DEV on does contain them, so the check could fail.
import { execFile } from 'node:child_process'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { afterAll, describe, expect, it } from 'vitest'
import { LOBBY_FIXTURE_MARKER } from '@/features/game/dev/lobbyGame'
import { UNVALIDATED_FIXTURE_MARKER } from '@/features/decks/unvalidated/fixture'
import { PRECONS_FIXTURE_MARKER } from '@/features/precons/dev/fixture'
import { BULK_READS_FIXTURE_MARKER } from '@/features/bulk-reads/dev/fixture'
import { READS_FIXTURE_MARKER } from '@/features/reads/dev/fixture'
import { SUPPORT_FIXTURE_MARKER } from '@/features/cardSupport/dev/fixture'
import { DECKS_FIXTURE_MARKER, LONG_DECK_NAME } from '@/features/decks/dev/fixture'
import { GAMES_FIXTURE_MARKER } from '@/features/games/dev/fixture'
import { LONG_HOST, PLAY_FIXTURE_MARKER } from '@/features/browser/dev/fixture'
import { REPLAY_FIXTURE_MARKER } from '@/features/replay/dev/fixture'
import { BUILDER_FIXTURE_MARKER } from '@/features/builder/dev/fixture'
import { COMMANDERS } from './dev/cards'
import { DEAL_MARKER } from './deal/dealTable'
import { FIXTURE_MARKER } from './dev/fixture'

const run = promisify(execFile)
const webRoot = join(import.meta.dirname, '../../..')
const vite = join(webRoot, 'node_modules/vite/bin/vite.js')
const made: string[] = []

/** Builds the app into a fresh directory with the given NODE_ENV and returns the text of every file in it. */
async function build(nodeEnv: 'production' | 'development'): Promise<Map<string, string>> {
  const out = await mkdtemp(join(tmpdir(), `table-${nodeEnv}-`))
  made.push(out)
  await run(process.execPath, [vite, 'build', '--outDir', out, '--emptyOutDir', '--logLevel', 'error'], {
    cwd: webRoot,
    env: { ...process.env, NODE_ENV: nodeEnv },
  })
  const files = new Map<string, string>()
  for (const entry of await readdir(out, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !/\.(js|css|html)$/.test(entry.name)) continue
    const path = join(entry.parentPath, entry.name)
    files.set(path.slice(out.length), await readFile(path, 'utf8'))
  }
  return files
}

const FIXTURE_TRACES = [
  FIXTURE_MARKER,
  COMMANDERS[0].name,
  'Sakashima of a Thousand Faces',
  LOBBY_FIXTURE_MARKER,
  DEAL_MARKER,
  PRECONS_FIXTURE_MARKER,
  BULK_READS_FIXTURE_MARKER,
  READS_FIXTURE_MARKER,
  SUPPORT_FIXTURE_MARKER,
  'Tidecaller of the Long Shoal',
  UNVALIDATED_FIXTURE_MARKER,
  'Wolfeschlegelsteinhausenbergerdo',
  DECKS_FIXTURE_MARKER,
  LONG_DECK_NAME,
  PLAY_FIXTURE_MARKER,
  GAMES_FIXTURE_MARKER,
  LONG_HOST,
  REPLAY_FIXTURE_MARKER,
  BUILDER_FIXTURE_MARKER,
  'Cogwork Librarian',
]
const filesWith = (files: Map<string, string>, text: string): string[] =>
  [...files].filter(([, content]) => content.includes(text)).map(([name]) => name)

afterAll(async () => {
  await Promise.all(made.map((dir) => rm(dir, { recursive: true, force: true })))
})

describe('the dev table route in a build', () => {
  // Both builds run at once; each takes a second or two.
  const builds = Promise.all([build('production'), build('development')])

  it('leaves the fixture out of the production bundle', async () => {
    const [production] = await builds
    expect(production.size).toBeGreaterThan(3)
    for (const trace of FIXTURE_TRACES) expect(filesWith(production, trace), trace).toEqual([])
  }, 90_000)

  it('still serves the route, which answers "not found" in production', async () => {
    const [production] = await builds
    const route = [...production].filter(([name]) => /dev\.table/.test(name))
    expect(route).toHaveLength(1)
    expect([...production].filter(([name]) => /dev\.lobby/.test(name))).toHaveLength(1)
  }, 90_000)

  it('puts the fixture in a chunk of its own when DEV is on, which is how the check above can fail', async () => {
    const [, development] = await builds
    const [name] = filesWith(development, FIXTURE_MARKER)
    // The dev table and the dev replay share the table fixture, so it may stand in a chunk of its own beside both.
    expect(name).toMatch(/DevTableRoute|^\/assets\/fixture-/)
    expect(filesWith(development, COMMANDERS[0].name).length).toBeGreaterThan(0)
    const [lobby] = filesWith(development, LOBBY_FIXTURE_MARKER)
    expect(lobby).toMatch(/DevLobbyRoute/)
    expect(filesWith(development, DEAL_MARKER)[0]).toMatch(/DevDealRoute/)
    const [precons] = filesWith(development, PRECONS_FIXTURE_MARKER)
    expect(precons).toMatch(/DevPreconsRoute/)
    const [unvalidated] = filesWith(development, UNVALIDATED_FIXTURE_MARKER)
    expect(unvalidated).toMatch(/DevUnvalidatedRoute/)
    const [reads] = filesWith(development, READS_FIXTURE_MARKER)
    expect(reads).toMatch(/DevReadRoute/)
    const [bulk] = filesWith(development, BULK_READS_FIXTURE_MARKER)
    expect(bulk).toMatch(/DevBulkReadRoute/)
    expect(filesWith(development, DECKS_FIXTURE_MARKER)[0]).toMatch(/DevDecksRoute/)
    expect(filesWith(development, PLAY_FIXTURE_MARKER)[0]).toMatch(/DevPlayRoute/)
    expect(filesWith(development, GAMES_FIXTURE_MARKER)[0]).toMatch(/DevGamesRoute/)
    expect(filesWith(development, REPLAY_FIXTURE_MARKER)[0]).toMatch(/DevReplayRoute/)
    expect(filesWith(development, BUILDER_FIXTURE_MARKER)[0]).toMatch(/DevBuilderRoute/)
  }, 90_000)
})
