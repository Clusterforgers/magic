/**
 * How a long game feels on a slow processor: four boards of thirty permanents and more, whole turns of bots and a person,
 * at four times the work (docs/performance.md, Late in a game).
 *
 *   node web/bench/late.mjs --ref <commit> --out <dir> [--only precons,built] [--sizes 1400x900,390x844]
 *     [--turns 8] [--minutes 4] [--slow 4] [--together 2] [--profile]
 *   node web/bench/late.mjs --built <web dir>,<server> ...      a web folder with `app` and `dev`, and a server, as they are
 *   node web/bench/late.mjs --read <dir> [--read <dir>]         the table of kept runs, side by side
 *
 * `--profile` keeps which functions the slow frames spend their time in (`slow.json`), for a build that keeps its names.
 */
import { chromium } from '@playwright/test'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { LATE, lateTable } from './evening/lateTables.mjs'
import { counted, lateTableOf } from './evening/lateReport.mjs'
import { lateWatch } from './evening/lateWatch.mjs'
import { BROWSER } from './evening/replayed.mjs'
import { Seated } from './evening/seated.mjs'
import { start } from './evening/start.mjs'
import { build, describe, serve } from './lib/build.mjs'
import { cardAnswers } from './lib/cardAnswers.mjs'
import { slowest } from './speed/profile.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    built: { type: 'string' },
    read: { type: 'string', multiple: true },
    out: { type: 'string' },
    only: { type: 'string' },
    sizes: { type: 'string', default: '1400x900,390x844' },
    turns: { type: 'string', default: '8' },
    minutes: { type: 'string', default: '4' },
    slow: { type: 'string', default: '4' },
    together: { type: 'string', default: '2' },
    profile: { type: 'boolean', default: false },
  },
})
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

if (options.read !== undefined) {
  console.log(
    lateTableOf(
      options.read.map((dir) => ({
        dir,
        games: JSON.parse(readFileSync(path.join(dir, 'late.json'), 'utf8')),
      })),
    ),
  )
  process.exit(0)
}
if (options.out === undefined || (options.ref === undefined) === (options.built === undefined))
  throw new Error('usage: node web/bench/late.mjs (--ref <commit> | --built <web>,<server>) --out <dir>')
const out = path.resolve(options.out)

/** The two parts of `--built` as `serve` takes them. */
function builtOf(given) {
  const [web, server] = given.split(',').map((one) => path.resolve(one))
  const wire = readFileSync(path.join(import.meta.dirname, '../src/protocol/generated/index.ts'), 'utf8')
  return { web, server, protocol: Number(/PROTOCOL_VERSION = (\d+)/.exec(wire)?.[1] ?? 1) }
}

async function play(browser, servers, game, size) {
  const [width, height] = size.split('x').map(Number)
  const touch = width < 600
  const context = await browser.newContext({
    viewport: { width, height },
    hasTouch: touch,
    isMobile: touch,
    deviceScaleFactor: touch ? 2 : 1,
    colorScheme: 'dark',
    serviceWorkers: 'block',
  })
  await context.addInitScript(lateWatch)
  const table = lateTable(game)
  await cardAnswers(context, table)
  const page = await context.newPage()
  const who = { names: table.seats.map(({ name }) => name), me: 0, foes: [1, 2, 3], shared: false }
  const id = `${game.id}-${width}`
  const seated = new Seated(page, who, touch, path.join(out, id))
  // A picture holds the page for longer than the frames that are counted.
  seated.picture = async () => undefined
  await page.goto(await start(servers, id, table))
  await page.locator('[data-region="bar"]').waitFor()
  const cdp = await context.newCDPSession(page)
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: Number(options.slow) })
  // The table has come to rest before anything is counted.
  await page.waitForTimeout(4000)
  const [from, since] = await page.evaluate(() => {
    window.__late.began = performance.now()
    return [window.__late.began, Date.now()]
  })
  if (options.profile) {
    await cdp.send('Profiler.enable')
    await cdp.send('Profiler.setSamplingInterval', { interval: 1000 })
    await cdp.send('Profiler.start')
  }
  const opened = seated.seen.turn.number
  const until = Date.now() + Number(options.minutes) * 60_000
  // Whole turns are counted: the play ends with the turn that fills the number.
  const over = setInterval(() => {
    if (seated.seen.turn.number - opened >= Number(options.turns)) seated.ended = true
  }, 200)
  await seated.play(until)
  clearInterval(over)
  const saw = await page.evaluate(() => ({ ...window.__late, ended: performance.now() }))
  const turns = Math.max(seated.seen.turn.number - opened, 1)
  if (options.profile) {
    const { profile } = await cdp.send('Profiler.stop')
    const clock = await page.evaluate(() => performance.now())
    const { metrics } = await cdp.send('Performance.enable').then(() => cdp.send('Performance.getMetrics'))
    const stamp = metrics.find(({ name }) => name === 'Timestamp').value * 1e6
    const slow = saw.frames.filter((one) => one.at >= from).map((one) => [one.at, one.at + one.ms])
    writeFileSync(
      path.join(out, id, 'slow.json'),
      JSON.stringify(slowest(profile, slow, stamp - clock * 1000), null, 1),
    )
  }
  const permanents = [...seated.seen.objects.values()].filter((one) => one.zone === 'Battlefield').length
  await context.close()
  say(
    `${id}: ${turns} turns in ${Math.round((Date.now() - since) / 1000)} s, ${permanents} permanents, ${seated.stuck} times stuck`,
  )
  return counted({
    id,
    size,
    turns,
    permanents,
    from,
    since,
    saw,
    frames: path.join(out, id, 'frames.jsonl'),
  })
}

const built =
  options.built === undefined
    ? await build(await describe(options.ref, undefined, { fast: true }), say)
    : builtOf(options.built)
const servers = await serve(built, { MTG_DWELL_MS: '250-700', MTG_BOT_THINKERS: '2' })
const browser = await chromium.launch(BROWSER)
try {
  mkdirSync(out, { recursive: true })
  const wanted = options.only?.split(',')
  const queue = LATE.filter(({ id }) => wanted === undefined || wanted.includes(id)).flatMap((game) =>
    options.sizes.split(',').map((size) => ({ game, size })),
  )
  const found = []
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let one = queue.shift(); one !== undefined; one = queue.shift())
        await play(browser, servers, one.game, one.size)
          .then((game) => found.push(game))
          .catch((error) => say(`${one.game.id} ${one.size}: ${error.message}`))
    }),
  )
  writeFileSync(path.join(out, 'late.json'), JSON.stringify(found, null, 1))
  console.log(lateTableOf([{ dir: out, games: found }]))
} finally {
  await browser.close()
  servers.stop()
}
