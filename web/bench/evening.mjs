/**
 * Whole games against bots at the live pace, played in the page as a person would: docs/ui-measure.md, An evening.
 *
 *   node web/bench/evening.mjs --ref <commit> --out <dir> [--only game-1,game-5] [--minutes 90] [--together 3]
 *     [--stack-stops Answerable] [--skip-idle]
 */
import { chromium } from '@playwright/test'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { GAMES, HEIGHTS, KINDS, foesOf, tableOf } from './evening/decks.mjs'
import { summary, write } from './evening/report.mjs'
import { Seated } from './evening/seated.mjs'
import { watch } from './evening/watch.mjs'
import { build, describe, serve } from './lib/build.mjs'
import { start } from './evening/start.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    out: { type: 'string' },
    only: { type: 'string' },
    minutes: { type: 'string', default: '90' },
    together: { type: 'string', default: '3' },
    // The level of the "Stack stops" setting the player holds: All, Answerable, Opponents or Aimed.
    'stack-stops': { type: 'string', default: 'All' },
    // Whether the player holds "Skip stops with nothing new to do".
    'skip-idle': { type: 'boolean', default: false },
  },
})
if (options.ref === undefined || options.out === undefined)
  throw new Error('usage: node web/bench/evening.mjs --ref <commit> --out <dir>')
const out = path.resolve(options.out)
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

async function play(browser, servers, game) {
  const touch = HEIGHTS[game.size] === 390 || game.size === 390
  const made = tableOf(game)
  const context = await browser.newContext({
    viewport: { width: game.size, height: HEIGHTS[game.size] },
    hasTouch: touch,
    isMobile: touch,
    deviceScaleFactor: touch ? 2 : 1,
    colorScheme: 'dark',
    serviceWorkers: 'block',
  })
  await context.addInitScript(watch)
  // The page gives the table the choices of its own device as it joins, so the level is held there.
  const choices = {
    order_triggers: false,
    assign_damage: false,
    smart_stops: false,
    ...(options['skip-idle'] ? { skip_idle: true } : {}),
    ...(options['stack-stops'] === 'All' ? {} : { stack_stops: options['stack-stops'] }),
  }
  await context.addInitScript(
    (held) => localStorage.setItem('mtg.autoChoices', held),
    JSON.stringify(choices),
  )
  const page = await context.newPage()
  const who = {
    names: made.seats.map((seat) => seat.name),
    me: 0,
    foes: foesOf(KINDS[game.kind](game.from)),
    shared: made.house_rules !== undefined,
  }
  const seated = new Seated(page, who, touch, path.join(out, game.id))
  await page.goto(await start(servers, game.id, made))
  await seated.play(Date.now() + Number(options.minutes) * 60_000)
  await context.close()
  const { ended, seen, stuck } = seated
  say(`${game.id} ${ended ? 'is over' : 'was stopped'} on turn ${seen.turn.number}; ${stuck} times stuck`)
}

const version = await describe(options.ref, undefined, { fast: true })
const servers = await serve(await build(version, say), { MTG_DWELL_MS: '250-700', MTG_BOT_THINKERS: '4' })
const browser = await chromium.launch({
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
})
try {
  mkdirSync(out, { recursive: true })
  const wanted = options.only?.split(',')
  const games = GAMES.filter((game) => wanted === undefined || wanted.includes(game.id))
  const queue = [...games]
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let game = queue.shift(); game !== undefined; game = queue.shift())
        await play(browser, servers, game).catch((error) => say(`${game.id}: ${error.message}`))
    }),
  )
  const found = games.map((game) => summary(path.join(out, game.id, 'record.jsonl'), game))
  writeFileSync(
    path.join(out, 'evening.json'),
    JSON.stringify({ commit: version.commit, games: found }, null, 1),
  )
  writeFileSync(path.join(out, 'evening.md'), write([{ label: options.ref, games: found }]))
  say(`${out}/evening.md`)
} finally {
  await browser.close()
  servers.stop()
}
