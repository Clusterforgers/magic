/**
 * The moments of a recorded evening on another version of the page: docs/ui-measure.md, An evening. The page of `--ref`
 * is fed the frames the server sent in the recorded game, so two versions are pictured at the very same moments.
 *
 *   node web/bench/evening/again.mjs --run <evening dir> --walk <walk dir> --ref <commit> --out <dir> [--games duel-390]
 *
 * `--server` names a commit whose built server stands behind the page, for the rest of the site: the game never asks it.
 * `--out` becomes a walk of its own (its pictures, briefs and key), which readers answer as they do any other.
 */
import { chromium } from '@playwright/test'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from '../lib/build.mjs'
import { GAMES } from './decks.mjs'
import { BROWSER, linesOf, replayed } from './replayed.mjs'

/** Before a moment the frames come at the pace they were recorded at for this long, so what stands for seconds is on show. */
const LIVE_MS = 7000
/** A picture was noted once it was taken: the page stood so this long before. */
const TAKEN_MS = 150

const { values: options } = parseArgs({
  options: {
    run: { type: 'string' },
    walk: { type: 'string' },
    ref: { type: 'string' },
    server: { type: 'string' },
    out: { type: 'string' },
    games: { type: 'string' },
    together: { type: 'string', default: '3' },
    light: { type: 'boolean', default: false },
  },
})
const out = path.resolve(options.out)
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

async function show(browser, servers, game, key) {
  const place = path.join(path.resolve(options.run), game.id)
  const times = new Map(
    linesOf(path.join(place, 'record.jsonl'))
      .filter((line) => line.what === 'picture')
      .map((line) => [line.name, line.t - TAKEN_MS]),
  )
  const { page, context, playTo } = await replayed(browser, servers, options.run, game, options)
  for (const [name, moment] of key) {
    await playTo(times.get(path.basename(moment.file)), LIVE_MS)
    await page.screenshot({ path: path.join(out, name), type: 'jpeg', quality: 70 })
  }
  await context.close()
  say(`${game.id}: ${key.length} moments`)
}

const version = await describe(options.ref, undefined, { fast: true })
if (options.server !== undefined)
  version.serverKey = (await describe(options.server, undefined, { fast: true })).serverKey
const servers = await serve(await build(version, say))
const browser = await chromium.launch(BROWSER)
try {
  mkdirSync(path.join(out, 'answers'), { recursive: true })
  const walk = path.resolve(options.walk)
  const all = Object.entries(JSON.parse(readFileSync(path.join(walk, 'key.json'), 'utf8')))
  const of = (game) => all.filter(([name]) => name.replace(/-\d+\.jpg$/, '') === game.id)
  const wanted = options.games?.split(',')
  const queue = GAMES.filter(
    (game) => of(game).length > 0 && (wanted === undefined || wanted.includes(game.id)),
  )
  writeFileSync(path.join(out, 'key.json'), JSON.stringify(Object.fromEntries(all), null, 1))
  for (const game of queue) {
    const brief = readFileSync(path.join(walk, `${game.id}.txt`), 'utf8')
    writeFileSync(path.join(out, `${game.id}.txt`), brief.replaceAll(walk, out))
  }
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let game = queue.shift(); game !== undefined; game = queue.shift())
        await show(browser, servers, game, of(game)).catch((error) => say(`${game.id}: ${error.message}`))
    }),
  )
} finally {
  await browser.close()
  servers.stop()
}
