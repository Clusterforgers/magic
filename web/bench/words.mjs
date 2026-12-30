/**
 * How often each line of the log comes up: reads recorded bot games (`cargo run -p mtg-stats --example moments --
 * film commander 318 <file>`) through the very log the page draws, writes one text of each game and counts the lines
 * by shape, names and numbers left out.
 *
 *   node web/bench/words.mjs <folder of films> <folder for the texts> [viewer seat, "watch" for a spectator]
 */
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { createServer } from 'vite'

const [films, out, side = '0'] = process.argv.slice(2)
if (films === undefined || out === undefined) throw new Error('words.mjs <films> <out> [seat|watch]')
const viewer = side === 'watch' ? null : Number(side)
const NAMES = ['Ada', 'Bo', 'Cy', 'Dee']
const PERMANENT = ['Artifact', 'Battle', 'Creature', 'Enchantment', 'Land', 'Planeswalker']

const web = path.resolve(import.meta.dirname, '..')
const server = await createServer({
  root: web,
  configFile: false,
  resolve: { alias: { '@': path.join(web, 'src') } },
  server: { middlewareMode: true, hmr: false, ws: false },
  appType: 'custom',
  logLevel: 'error',
  optimizeDeps: { noDiscovery: true, include: [] },
})
const load = (file) => server.ssrLoadModule(`/src/${file}`)
const { foldLog } = await load('features/table/logFold.ts')
const { appendLog } = await load('play/store.ts')
const { applyBatch, fromFirstBatch, indexById } = await load('play/view.ts')
const { withWholeObjects } = await load('net/alike.ts')

/** The whole log of a film, the last names of everything it showed and its last view. */
function whole(steps) {
  const known = new Map()
  let view = fromFirstBatch(steps[0])
  const log = [...appendLog([], 0, steps[0].events)]
  const note = (objects) => {
    for (const one of objects) if (one.name !== '') known.set(one.id, one)
  }
  note(view.objects)
  for (const step of steps.slice(1)) {
    const before = indexById(view.objects)
    view = applyBatch(view, step)
    note(view.objects)
    note(step.shown ?? [])
    const after = indexById(view.objects)
    // In pieces: the page keeps only the newest entries.
    for (let at = 0; at < step.events.length; at += 400)
      log.push(
        ...appendLog([], step.from_seq + at, step.events.slice(at, at + 400), before, after, step.shown),
      )
  }
  return { log, known, view }
}

/** A line without the names and numbers of its game. */
function shape(text, names) {
  let said = text
  for (const name of names) said = said.replaceAll(name, '#')
  return said
    .replace(/\b(Ada|Bo|Cy|Dee)\b/g, '@')
    .replace(/\d+/g, 'N')
    .replace(/#(?:(?:, | and |, and )#)+/g, '#s')
}

mkdirSync(out, { recursive: true })
const counts = new Map()
const files = readdirSync(films).filter((file) => file.endsWith('.json'))
for (const file of files) {
  const { steps } = JSON.parse(readFileSync(path.join(films, file), 'utf8'))
  const { log, known, view } = whole(steps.map(withWholeObjects))
  const lines = foldLog(
    log,
    {
      seat: (seat) => NAMES[seat],
      card: (id) => known.get(id)?.name ?? 'a card',
      owner: (id) => known.get(id)?.owner,
      ability: (id) => known.get(id)?.source,
      granter: (id) => known.get(id)?.granter,
      permanent: (id) => known.get(id)?.types.some((type) => PERMANENT.includes(type)) ?? false,
      clauses: (id) => known.get(id)?.manual?.map((clause) => clause.text) ?? [],
    },
    { seats: [], players: view.players, viewer },
  )
  writeFileSync(
    path.join(out, file.replace('.json', '.txt')),
    lines
      .map((line) => `${line.kind === 'play' ? (line.minor ? '  . ' : '  ') : '== '}${line.text}`)
      .join('\n'),
  )
  const names = [...new Set([...known.values()].map((one) => one.name))].sort((a, b) => b.length - a.length)
  for (const line of lines) {
    const key = shape(line.text, names)
    const held = counts.get(key) ?? { count: 0, games: new Set(), minor: line.minor, example: line.text }
    held.count += 1
    held.games.add(file)
    counts.set(key, held)
  }
}
const rows = [...counts].sort((a, b) => b[1].count - a[1].count)
writeFileSync(
  path.join(out, 'counts.tsv'),
  ['count\tgames\tquiet\tshape\texample']
    .concat(
      rows.map(([key, { count, games, minor, example }]) =>
        [count, games.size, minor ? 'quiet' : '', key, example].join('\t'),
      ),
    )
    .join('\n'),
)
process.stdout.write(
  `${files.length} games, ${rows.reduce((sum, [, one]) => sum + one.count, 0)} lines, ${rows.length} shapes\n`,
)
await server.close()
