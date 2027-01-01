/**
 * A whole game played by hand through pictures: docs/ui-measure.md, An evening. It seats a player at a table of bots, as an
 * evening does, and takes their touches one by one, so somebody who sees the screen alone can play it to its end.
 *
 *   node web/bench/evening/hand.mjs --ref <commit> --out <dir> --games giant-390,boss-390 [--port 7300]
 *
 * Each game listens on a port of its own, from `--port` on in the order named:
 *   curl 'localhost:7300/look'                 a picture of the screen as it is
 *   curl 'localhost:7300/tap?x=200&y=790'      a touch, then a picture once the table rests or asks again
 *   curl 'localhost:7300/tap?x=200&y=790&until=asked'   the same, and the picture waits until the seat is asked, 40 s at most
 *   curl 'localhost:7300/hold?x=60&y=600'      a finger held on a card; the mouse resting on it at a laptop's size
 *   curl 'localhost:7300/wheel?x=60&y=600&to=0,300'     the mouse wheel over a point
 *   curl 'localhost:7300/key?name=Space'       a key
 *   curl 'localhost:7300/swipe?x=300&y=600&to=80,600'
 *   curl 'localhost:7300/wait'                 waits until the seat is asked, 40 s at most
 * An answer names the picture, after those taken meanwhile of what the others did (a spell, an attack, a death).
 * `presses.jsonl` keeps every touch with its time and `frames.jsonl` every message, which `again.mjs` reads.
 */
import { chromium } from '@playwright/test'
import { appendFileSync, mkdirSync } from 'node:fs'
import { createServer } from 'node:http'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from '../lib/build.mjs'
import { BY_HAND, GAMES, HEIGHTS, tableOf, touched } from './decks.mjs'
import { BROWSER } from './replayed.mjs'
import { start } from './start.mjs'
import { LOOKS_AT } from './told.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    server: { type: 'string' },
    out: { type: 'string' },
    games: { type: 'string' },
    port: { type: 'string', default: '7300' },
  },
})
if (options.ref === undefined || options.out === undefined || options.games === undefined)
  throw new Error('usage: node web/bench/evening/hand.mjs --ref <commit> --out <dir> --games <ids>')
/** The table rests when no message came for this long; a picture waits for that at most so long. */
const REST_MS = 900
const MOST_MS = 6000
const ASKED_MS = 40_000
/** What the others do is looked at this long after it came, at most once in `APART_MS` and `MOST_LOOKS` times between two touches. */
const LOOK_MS = 700
const APART_MS = 1500
const MOST_LOOKS = 5
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

/** The name of an event, public or hidden. */
function nameOf(event) {
  const [inside] = Object.values(event)
  return typeof inside === 'string' ? inside : Object.keys(inside)[0]
}

/** Seats a player at `game` and answers their touches on `port`. */
async function seat(browser, servers, game, port) {
  const place = path.join(path.resolve(options.out), game.id)
  mkdirSync(place, { recursive: true })
  const context = await browser.newContext({
    viewport: { width: game.size, height: HEIGHTS[game.size] },
    hasTouch: touched(game.size),
    isMobile: touched(game.size),
    deviceScaleFactor: 1,
    colorScheme: 'dark',
    serviceWorkers: 'block',
  })
  const page = await context.newPage()
  const mouse = !touched(game.size)
  const keep = (way, payload) =>
    appendFileSync(
      path.join(place, 'frames.jsonl'),
      `${JSON.stringify({ t: Date.now(), way, text: String(payload) })}\n`,
    )
  page.on('pageerror', (error) => keep('error', error.stack))
  let heard = Date.now()
  let asked = false
  let over = false
  let count = 0
  let meanwhile = []
  let looked = 0
  page.on('websocket', (socket) => {
    socket.on('framereceived', ({ payload }) => {
      keep('in', payload)
      const { type, events = [] } = JSON.parse(String(payload))
      if (events.some((event) => LOOKS_AT.has(nameOf(event))) && Date.now() - looked > APART_MS) {
        looked = Date.now()
        setTimeout(() => {
          if (meanwhile.length < MOST_LOOKS) meanwhile.push(picture().catch(() => 'missed'))
        }, LOOK_MS)
      }
      heard = Date.now()
      if (type === 'Decision') asked = true
      if (type === 'GameOver') over = true
    })
    socket.on('framesent', ({ payload }) => {
      keep('out', payload)
      if (JSON.parse(String(payload)).type.startsWith('Answer')) asked = false
    })
  })
  await page.goto(await start(servers, game.id, tableOf(game)))
  const rest = async () => {
    const began = Date.now()
    while (Date.now() - began < MOST_MS && Date.now() - Math.max(heard, began) < REST_MS)
      await page.waitForTimeout(100)
  }
  const picture = async () => {
    count += 1
    const file = path.join(place, `${String(count).padStart(4, '0')}.jpg`)
    await page.screenshot({ path: file, type: 'jpeg', quality: 80 })
    return `${file}${over ? ' (the game is over)' : ''}`
  }
  /** The picture of now after those of what came since the last touch. */
  const shown = async () => {
    const before = await Promise.all(meanwhile)
    meanwhile = []
    return [...before.map((file) => `meanwhile ${file}`), `now ${await picture()}`].join('\n')
  }
  const finger = await context.newCDPSession(page)
  const touch = (type, points) => finger.send('Input.dispatchTouchEvent', { type, touchPoints: points })
  const acts = {
    look: () => undefined,
    tap: ({ x, y }) => (mouse ? page.mouse.click(x, y) : page.touchscreen.tap(x, y)),
    key: ({ name }) => page.keyboard.press(name),
    wheel: async ({ x, y, to }) => {
      await page.mouse.move(x, y)
      await page.mouse.wheel(...to)
    },
    hold: async ({ x, y }) => {
      if (mouse) {
        await page.mouse.move(x, y, { steps: 4 })
        await page.waitForTimeout(900)
        return picture()
      }
      await touch('touchStart', [{ x, y }])
      await page.waitForTimeout(900)
      const held = await picture()
      await touch('touchEnd', [])
      return held
    },
    swipe: async ({ x, y, to }) => {
      if (mouse) {
        await page.mouse.move(x, y)
        await page.mouse.down()
        await page.mouse.move(...to, { steps: 10 })
        await page.mouse.up()
        return
      }
      const [endX, endY] = to
      await touch('touchStart', [{ x, y }])
      for (let step = 1; step <= 10; step += 1) {
        await touch('touchMove', [{ x: x + ((endX - x) * step) / 10, y: y + ((endY - y) * step) / 10 }])
        await page.waitForTimeout(16)
      }
      await touch('touchEnd', [])
    },
    wait: async () => {
      const began = Date.now()
      while (!asked && !over && Date.now() - began < ASKED_MS) await page.waitForTimeout(150)
    },
  }
  createServer((request, response) => {
    const url = new URL(request.url, 'http://localhost')
    const act = url.pathname.slice(1)
    const point = {
      x: Number(url.searchParams.get('x')),
      y: Number(url.searchParams.get('y')),
      name: url.searchParams.get('name') ?? '',
      to: (url.searchParams.get('to') ?? '').split(',').map(Number),
    }
    const answer = async () => {
      if (acts[act] === undefined) return `unknown: ${act}`
      appendFileSync(
        path.join(place, 'presses.jsonl'),
        `${JSON.stringify({ t: Date.now(), act, ...point })}\n`,
      )
      const held = await acts[act](point)
      if (held !== undefined) return held
      if (act !== 'look') await rest()
      if (url.searchParams.get('until') === 'asked') {
        await acts.wait()
        await rest()
      }
      return shown()
    }
    answer().then(
      (text) => response.end(`${text}\n`),
      (error) => response.end(`failed: ${error.message}\n`),
    )
  }).listen(port, '127.0.0.1')
  say(`${game.id} on port ${port}`)
}

const version = await describe(options.ref, undefined, { fast: true })
if (options.server !== undefined)
  version.serverKey = (await describe(options.server, undefined, { fast: true })).serverKey
const servers = await serve(await build(version, say), { MTG_DWELL_MS: '250-700', MTG_BOT_THINKERS: '4' })
const browser = await chromium.launch(BROWSER)
for (const end of ['SIGINT', 'SIGTERM'])
  process.on(end, () => {
    servers.stop()
    process.exit(0)
  })
const wanted = options.games.split(',')
for (const [index, id] of wanted.entries()) {
  const game = [...GAMES, ...BY_HAND].find((one) => one.id === id)
  if (game === undefined) throw new Error(`no game ${id}`)
  await seat(browser, servers, game, Number(options.port) + index)
}
