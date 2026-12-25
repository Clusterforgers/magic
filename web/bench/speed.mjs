/**
 * How long the client takes, on a phone and a desktop: docs/performance.md, Web client.
 *
 *   node web/bench/speed.mjs --a <ref> [--b <ref>] [--only load,press,motion,memory] [--repeats 5] [--out file.json]
 */
import { chromium } from '@playwright/test'
import { existsSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from './lib/build.mjs'
import { exposed, instrument, locate } from './lib/page.mjs'
import { seatGame } from './lib/table.mjs'
import { certificate, drawPictures, edge, packed } from './speed/edge.mjs'
import { memory } from './speed/memory.mjs'
import { MOTION_NAMES, motion } from './speed/motion.mjs'
import { LOAD_TABLE, MOVES } from './speed/scenes.mjs'
import { traced } from './speed/trace.mjs'

const { values: options } = parseArgs({
  options: {
    a: { type: 'string' },
    b: { type: 'string' },
    only: { type: 'string', default: 'load,press,motion,memory' },
    moves: { type: 'string' },
    repeats: { type: 'string', default: '5' },
    cpu: { type: 'string', default: '4,6' },
    out: { type: 'string' },
  },
})
if (options.a === undefined) throw new Error('usage: node web/bench/speed.mjs --a <ref> [--b <ref>]')
const only = new Set(options.only.split(','))
const repeats = Number(options.repeats)

const PHONE = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true }
const DESK = { viewport: { width: 1400, height: 900 }, deviceScaleFactor: 1 }
/** A phone on a poor connection: 150 ms there and back, 1.6 Mbit/s down. */
const SLOW_NET = { offline: false, latency: 150, downloadThroughput: 200_000, uploadThroughput: 94_000 }

const median = (values) => {
  const sorted = values.toSorted((a, b) => a - b)
  const half = Math.floor(sorted.length / 2)
  return sorted.length % 2 === 1 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2
}
/** The median of every number of like records. */
const middle = (records) =>
  Object.fromEntries(
    Object.keys(records[0]).map((key) => {
      const values = records.map((record) => record[key])
      if (typeof values[0] === 'object' && values[0] !== null) return [key, middle(values)]
      return [key, Math.round(median(values.map((value) => value ?? Number.NaN)) * 10) / 10]
    }),
  )

/** Installed before the page's scripts: notes when `marks` (name to selector) first stand in a painted frame. */
function watchFor(marks) {
  const stood = {}
  window.__stood = stood
  const look = () => {
    for (const [name, selector] of Object.entries(marks))
      if (stood[name] === undefined && document.querySelector(selector) !== null)
        stood[name] = performance.now()
    if (Object.keys(stood).length < Object.keys(marks).length) requestAnimationFrame(look)
  }
  requestAnimationFrame(look)
}

const MARKS = {
  home: { stands: 'main h1, main h2, main [data-slot="card"]' },
  table: {
    stands: 'section[aria-label="Game table"] [data-object-id]',
    asks: '[data-slot="primary-action"]',
  },
}

async function load(context, url, marks, cpu) {
  const page = await context.newPage()
  const cdp = await context.newCDPSession(page)
  await cdp.send('Network.enable')
  await cdp.send('Network.emulateNetworkConditions', SLOW_NET)
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: cpu })
  await cdp.send('Performance.enable', { timeDomain: 'threadTicks' })
  const requests = new Map()
  let zero = 0
  cdp.on('Network.requestWillBeSent', ({ requestId, request, timestamp }) => {
    if (zero === 0) zero = timestamp
    requests.set(requestId, { url: request.url, from: (timestamp - zero) * 1000, bytes: 0, cached: false })
  })
  cdp.on('Network.requestServedFromCache', ({ requestId }) => {
    requests.get(requestId).cached = true
  })
  cdp.on('Network.responseReceived', ({ requestId, response }) => {
    if (response.fromDiskCache) requests.get(requestId).cached = true
  })
  cdp.on('Network.loadingFinished', ({ requestId, encodedDataLength, timestamp }) => {
    Object.assign(requests.get(requestId) ?? {}, { to: (timestamp - zero) * 1000, bytes: encodedDataLength })
  })
  let told = null
  cdp.on('Network.webSocketFrameReceived', ({ response, timestamp }) => {
    if (told === null && response.payloadData.includes('"Snapshot"')) told = (timestamp - zero) * 1000
  })
  await page.addInitScript(watchFor, marks)
  await page.goto(url, { waitUntil: 'commit' })
  await page.waitForFunction(
    (count) => Object.keys(window.__stood ?? {}).length === count,
    Object.keys(marks).length,
    { timeout: 90_000, polling: 100 },
  )
  const { metrics } = await cdp.send('Performance.getMetrics')
  const spent = (name) => (metrics.find((one) => one.name === name)?.value ?? 0) * 1000
  const seen = await page.evaluate(() => ({
    ...window.__stood,
    paint: performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? null,
  }))
  const until = Math.max(...Object.keys(marks).map((name) => seen[name]))
  const all = [...requests.values()]
  const own = all.filter((one) => one.from <= until && !one.url.includes('/api/images/'))
  const record = {
    ...seen,
    ...(told === null ? {} : { snapshot: told }),
    script: spent('ScriptDuration'),
    style: spent('RecalcStyleDuration'),
    layout: spent('LayoutDuration'),
    task: spent('TaskDuration'),
    kB: own.reduce((sum, one) => sum + one.bytes, 0) / 1024,
    requests: own.filter((one) => !one.cached).length,
  }
  const urls = all.map((one) => one.url)
  const twice = [...new Set(urls.filter((one, at) => urls.indexOf(one) !== at))]
  await page.close()
  return { record, all, twice }
}

/** The bytes of script a page never ran, by file. */
async function unused(context, url, marks) {
  const page = await context.newPage()
  await page.coverage.startJSCoverage()
  await page.addInitScript(watchFor, marks)
  await page.goto(url)
  await page.waitForFunction((n) => Object.keys(window.__stood).length === n, Object.keys(marks).length)
  await page.waitForTimeout(300)
  const files = await page.coverage.stopJSCoverage()
  await page.close()
  return files.map(({ url: file, source, functions }) => {
    const ran = new Uint8Array(source.length).fill(1)
    for (const { ranges } of functions)
      for (const { startOffset, endOffset, count } of ranges)
        ran.fill(count > 0 ? 1 : 0, startOffset, endOffset)
    const dead = ran.reduce((sum, one) => sum + (one === 0 ? 1 : 0), 0)
    return { file: path.basename(file), size: source.length, unused: dead }
  })
}

/** Plays `move` up to its press, records the press and answers its times, shares and counts. */
async function press(browser, shape, servers, web, move, cpu) {
  const touch = shape.hasTouch === true
  const context = await browser.newContext({ ...shape, colorScheme: 'dark' })
  await context.addInitScript(instrument)
  const page = await context.newPage()
  const cdp = await context.newCDPSession(page)
  try {
    const game = await seatGame(servers, move)
    const heard = []
    page.on('websocket', (socket) =>
      socket.on('framereceived', ({ payload }) => heard.push({ at: Date.now(), payload: String(payload) })),
    )
    await page.goto(game.url.replace(servers.web, web))
    await locate(page, move.shows ?? 'css [data-slot="primary-action"]').waitFor({ timeout: 30_000 })
    await page.waitForTimeout(1200)
    const spotOf = async (target) => {
      const locator = locate(page, target)
      await locator.waitFor({ timeout: 10_000 })
      for (let tries = 0; ; tries += 1) {
        const spot = (await locator.isEnabled()) ? await locator.evaluate(exposed) : null
        if (spot !== null) return spot
        if (tries > 40) throw new Error(`"${target}" cannot be pressed`)
        await page.waitForTimeout(100)
      }
    }
    const tap = (spot) => (touch ? page.touchscreen.tap(spot.x, spot.y) : page.mouse.click(spot.x, spot.y))
    const lead = touch ? (move.touchSteps ?? move.steps) : move.steps
    for (const step of lead) {
      await tap(await spotOf(step))
      await page.waitForTimeout(1200)
    }
    const spot = await spotOf(touch ? (move.touch ?? move.press) : move.press)
    if (!touch) await page.mouse.move(spot.x, spot.y)
    await page.waitForTimeout(700)
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: cpu })
    await page.evaluate(() => {
      const frames = []
      window.__frames = frames
      const tick = (now) => {
        frames.push(now)
        requestAnimationFrame(tick)
      }
      requestAnimationFrame(tick)
      // The last change of the answer: the clock of the turn counts on, a second at a time, whatever happens.
      new MutationObserver((records) => {
        const holder = (node) => (node instanceof Element ? node : node.parentElement)
        if (records.some(({ target }) => !holder(target)?.closest('[data-slot="turn-time"]')))
          window.__settled = performance.now()
      }).observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true })
    })
    heard.length = 0
    const { own, counts } = await traced(cdp, async () => {
      await tap(spot)
      await page.waitForTimeout(2500)
    })
    const seen = await page.evaluate(() => {
      const { pressedAt, changedAt } = window.__bench
      const gaps = window.__frames
        .filter((at) => at >= pressedAt)
        .map((at, index, all) => (index === 0 ? 0 : at - all[index - 1]))
      return {
        first: changedAt - pressedAt,
        settled: window.__settled - pressedAt,
        over16: gaps.filter((gap) => gap > 17.5).length,
        over33: gaps.filter((gap) => gap > 34).length,
        worst: Math.max(...gaps),
      }
    })
    const texts = heard.map((one) => one.payload)
    for (const seat of [...game.across, game.mine]) seat.close()
    return {
      ...seen,
      ...own,
      ...counts,
      frames: texts.length,
      kB: texts.reduce((sum, text) => sum + text.length, 0) / 1024,
      gzipped: texts.reduce((sum, text) => sum + packed(text), 0) / 1024,
    }
  } finally {
    await context.close()
  }
}

const versions = [options.a, options.b].filter((ref) => ref !== undefined)
const trust = certificate()
const executablePath =
  process.env.CHROMIUM_PATH ??
  (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined)
const browser = await chromium.launch({ executablePath, args: [trust.flag] })
const stops = []
const results = {}
try {
  const pictures = await drawPictures(browser)
  const sides = []
  for (const ref of versions) {
    const built = await build(await describe(ref), console.log)
    const servers = await serve(built)
    const web = await edge(path.join(built.web, 'app'), servers.server, pictures, trust)
    stops.push(servers.stop, web.stop)
    sides.push({ ref, servers, web: web.url })
    results[ref] = { load: {}, press: {} }
  }
  const rates = options.cpu.split(',').map(Number)
  if (only.has('load')) {
    for (const cpu of rates) {
      const runs = new Map()
      const keep = (ref, name, record) => {
        const at = `${ref}|${name}`
        runs.set(at, [...(runs.get(at) ?? []), record])
      }
      for (let repeat = 0; repeat < repeats; repeat += 1)
        for (const { ref, servers, web } of repeat % 2 === 0 ? sides : sides.toReversed())
          for (const kind of ['home', 'table']) {
            const context = await browser.newContext({ ...PHONE, colorScheme: 'dark' })
            const game = kind === 'table' ? await seatGame(servers, { id: 'load', table: LOAD_TABLE }) : null
            const url = game === null ? `${web}/` : game.url.replace(servers.web, web)
            const first = await load(context, url, MARKS[kind], cpu)
            const again = await load(context, url, MARKS[kind], cpu)
            keep(ref, `${kind} first`, first.record)
            keep(ref, `${kind} again`, again.record)
            if (repeat === 0 && cpu === rates[0]) {
              const list = first.all.map((one) => ({ ...one, url: one.url.replace(web, '') }))
              results[ref].load[`${kind} requests`] = list
              results[ref].load[`${kind} twice`] = first.twice
              results[ref].load[`${kind} unused`] = await unused(context, url, MARKS[kind])
            }
            for (const seat of game === null ? [] : [...game.across, game.mine]) seat.close()
            await context.close()
          }
      for (const [at, records] of runs) {
        const [ref, name] = at.split('|')
        results[ref].load[`${name} ${cpu}x`] = middle(records)
        console.log(`${ref} ${name} ${cpu}x`, JSON.stringify(middle(records)))
      }
    }
  }
  if (only.has('press')) {
    const wanted = options.moves?.split(',')
    for (const [size, shape, cpu] of [
      ['phone', PHONE, rates[0]],
      ['desk', DESK, 1],
    ])
      for (const move of MOVES.filter((one) => wanted === undefined || wanted.includes(one.id))) {
        const runs = new Map(versions.map((ref) => [ref, []]))
        for (let repeat = 0; repeat < repeats; repeat += 1)
          for (const { ref, servers, web } of repeat % 2 === 0 ? sides : sides.toReversed())
            await press(browser, shape, servers, web, move, cpu).then(
              (record) => runs.get(ref).push(record),
              (error) => console.log(`${ref} ${size} ${move.id}: ${error.message.split('\n')[0]}`),
            )
        for (const [ref, records] of runs) {
          if (records.length === 0) continue
          results[ref].press[`${size} ${move.id}`] = middle(records)
          console.log(`${ref} ${size} ${move.id} ${cpu}x`, JSON.stringify(middle(records)))
        }
      }
  }
  if (only.has('motion'))
    for (const name of MOTION_NAMES)
      for (const { ref, servers, web } of sides) {
        const records = []
        for (let repeat = 0; repeat < repeats; repeat += 1)
          records.push(await motion(browser, DESK, servers, web, LOAD_TABLE, name, rates[0]))
        results[ref].motion = { ...results[ref].motion, [name]: middle(records) }
        console.log(`${ref} ${name} ${rates[0]}x`, JSON.stringify(middle(records)))
      }
  if (only.has('memory'))
    for (const { ref, servers, web } of sides) {
      const context = await browser.newContext({ ...PHONE, colorScheme: 'dark' })
      results[ref].memory = await memory(context, servers, web, LOAD_TABLE)
      for (const [when, seen] of Object.entries(results[ref].memory))
        console.log(`${ref} memory ${when}`, JSON.stringify(seen))
      await context.close()
    }
} finally {
  for (const stop of stops) stop()
  await browser.close()
}
if (options.out !== undefined) writeFileSync(options.out, JSON.stringify(results, null, 1))
process.exit(0)
