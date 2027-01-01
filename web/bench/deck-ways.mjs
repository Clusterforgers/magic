/**
 * Walks the ways from an idea to a deck in a game on the real server, each in a browser of its own, and counts what each
 * costs: docs/ui-measure.md, The way to a deck.
 *
 *   node web/bench/deck-ways.mjs --at <web with a database and precons> --out <dir>
 *     [--ways build,precon,paste,mend,tune,play,guest] [--sizes 1400x900,390x844,844x390] [--theme dark] [--together 3]
 *
 * The server needs cards and precons (`mtg-cli ingest`) and a high `MTG_REGISTER_PER_IP`. A way that offers no step
 * says where it stopped and what stood on the page then.
 */
import { chromium } from '@playwright/test'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { WAYS } from './decks/ways.mjs'
import { Walker, costOf } from './decks/walker.mjs'
import { BROWSER } from './evening/replayed.mjs'

const { values: options } = parseArgs({
  options: {
    at: { type: 'string' },
    out: { type: 'string' },
    ways: { type: 'string', default: Object.keys(WAYS).join(',') },
    sizes: { type: 'string', default: '1400x900,390x844,844x390' },
    theme: { type: 'string', default: 'dark' },
    together: { type: 'string', default: '3' },
  },
})
if (options.at === undefined || options.out === undefined)
  throw new Error('usage: node web/bench/deck-ways.mjs --at <web> --out <dir>')
const out = path.resolve(options.out)
mkdirSync(out, { recursive: true })
const browser = await chromium.launch(BROWSER)
const plays = options.ways
  .split(',')
  .flatMap((way) => options.sizes.split(',').map((size) => ({ way, size })))
const found = []

async function walk({ way, size }) {
  const [width, height] = size.split('x').map(Number)
  const walker = await Walker.start(browser, {
    at: options.at,
    size: { width, height, touch: Math.min(width, height) < 400 },
    theme: options.theme,
    place: path.join(out, `${way}-${size}`),
  })
  const stopped = await WAYS[way](walker).then(
    () => null,
    (error) => error.message.split('\n')[0],
  )
  const record = { way, size, stopped, ...costOf(walker), notes: walker.notes, steps: walker.steps }
  if (stopped !== null) record.there = await walker.words()
  await walker.picture('last')
  await walker.close()
  writeFileSync(path.join(walker.place, 'record.json'), JSON.stringify(record, null, 1))
  found.push(record)
  console.log(
    `${way} ${size}: ${record.presses} presses, ${record.typed} keys, ${record.expert} s, ${record.windows} windows, ${record.words} words${stopped === null ? '' : `; stopped: ${stopped}`}`,
  )
}

await Promise.all(
  Array.from({ length: Number(options.together) }, async () => {
    for (let next = plays.shift(); next !== undefined; next = plays.shift()) await walk(next)
  }),
)
await browser.close()
const order = (one) => `${Object.keys(WAYS).indexOf(one.way)} ${one.size}`
found.sort((a, b) => order(a).localeCompare(order(b), 'en', { numeric: true }))
writeFileSync(
  path.join(out, 'ways.md'),
  [
    '| Way | Size | Presses | Keys | Expert s | Windows | Words | Scrolls | Ends |',
    '| --- | --- | --- | --- | --- | --- | --- | --- | --- |',
    ...found.map(
      (one) =>
        `| ${one.way} | ${one.size} | ${one.presses} | ${one.typed} | ${one.expert} | ${one.windows} | ${one.words} | ${one.scrolls} | ${one.stopped ?? 'reached'} |`,
    ),
    '',
    ...found.flatMap((one) => one.notes.map((note) => `- ${one.way} ${one.size}: ${note}`)),
    '',
  ].join('\n'),
)
console.log(readFileSync(path.join(out, 'ways.md'), 'utf8'))
