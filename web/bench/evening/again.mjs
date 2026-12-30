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
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from '../lib/build.mjs'
import { GAMES, HEIGHTS, tableOf } from './decks.mjs'
import { previewOf, script } from './frames.mjs'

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
const lines = (file) =>
  readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))

async function show(browser, servers, game, key) {
  const place = path.join(path.resolve(options.run), game.id)
  const { heard, forecasts } = script(lines(path.join(place, 'frames.jsonl')))
  const times = new Map(
    lines(path.join(place, 'record.jsonl'))
      .filter((line) => line.what === 'picture')
      .map((line) => [line.name, line.t - TAKEN_MS]),
  )
  const touch = HEIGHTS[game.size] === 390 || game.size === 390
  const context = await browser.newContext({
    viewport: { width: game.size, height: HEIGHTS[game.size] },
    hasTouch: touch,
    isMobile: touch,
    deviceScaleFactor: touch ? 2 : 1,
    colorScheme: options.light ? 'light' : 'dark',
    serviceWorkers: 'block',
  })
  const page = await context.newPage()
  let socket = null
  let next = 0
  const joined = new Promise((resolve) => {
    void page.routeWebSocket(/\/ws\//, (route) => {
      route.onMessage((text) => {
        const message = JSON.parse(String(text))
        if (message.type === 'Join' && socket === null) {
          socket = route
          resolve()
        }
        if (message.type !== 'Preview') return
        const known = forecasts.get(previewOf(message))
        if (known !== undefined) route.send(known)
      })
    })
  })
  const { game: id, player } = JSON.parse(heard[0].text)
  // The server behind the page never heard of the game, so the names of its seats come from here.
  const { format, seats } = tableOf(game)
  await page.route(`**/api/games/${id}`, (route) =>
    route.fulfill({
      json: {
        format,
        started: true,
        seats: seats.map(({ name }, seat) => ({ seat, name })),
        connected: seats.map((_, seat) => seat),
        ready: seats.map((_, seat) => seat),
        result: null,
        visibility: 'invite',
        manual_play: false,
      },
    }),
  )
  await page.goto(`${servers.web}/game/${id}#seat=${player}&token=again`)
  await joined
  const sendUntil = (t) => {
    for (; next < heard.length && heard[next].t <= t; next += 1) socket.send(heard[next].text)
  }
  for (const [name, moment] of key) {
    const at = times.get(path.basename(moment.file))
    sendUntil(at - LIVE_MS)
    const began = Date.now()
    while (Date.now() - began < LIVE_MS) {
      sendUntil(at - LIVE_MS + Date.now() - began)
      await page.waitForTimeout(30)
    }
    sendUntil(at)
    await page.screenshot({ path: path.join(out, name), type: 'jpeg', quality: 70 })
  }
  await context.close()
  say(`${game.id}: ${key.length} moments`)
}

const version = await describe(options.ref, undefined, { fast: true })
if (options.server !== undefined)
  version.serverKey = (await describe(options.server, undefined, { fast: true })).serverKey
const servers = await serve(await build(version, say))
const browser = await chromium.launch({
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
})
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
