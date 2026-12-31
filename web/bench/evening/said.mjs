/**
 * What the table says at the moments of a recorded evening, for questions about one part of it: docs/ui-measure.md, What a part says.
 *
 *   node web/bench/evening/said.mjs --run <evening dir> --ref <commit> --out <file.jsonl>               # finds the parts
 *   node web/bench/evening/said.mjs --run <evening dir> --ref <commit> --out <dir> --moments <list.json> # pictures them
 *
 * The first writes for each moment that stood still what the parts of `PARTS` said. The second takes a list of
 * `{name, game, t}` and writes `<name>.jpg` of each, with a last word to tell the versions apart by (`--as b`).
 */
import { chromium } from '@playwright/test'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from '../lib/build.mjs'
import { GAMES } from './decks.mjs'
import { BROWSER, replayed } from './replayed.mjs'

/** The parts of the table a question can be about, by their slot. */
const PARTS = {
  chip: '[data-stack-chip]',
  more: '[data-slot=stack-more]',
  waiting: '[data-slot=waiting-line]',
  second: '[data-slot=secondary-action]',
  first: '[data-slot=primary-action]',
  dot: '[data-slot=priority-dot]',
  mark: '[data-slot=waiting-mark]',
  life: '[data-slot=life-forecast]',
  yield: '[data-slot=yield-indicator]',
}
/** A moment stood still when no frame came for this long after it; it is looked at this long after its last frame. */
const STILL_MS = 450
const LOOK_MS = 400

const { values: options } = parseArgs({
  options: {
    run: { type: 'string' },
    ref: { type: 'string' },
    server: { type: 'string' },
    out: { type: 'string' },
    moments: { type: 'string' },
    as: { type: 'string', default: '' },
    together: { type: 'string', default: '4' },
    light: { type: 'boolean', default: false },
  },
})
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

/** What each part says on the page now: its words, or its name for a reader where it is a sign. */
const read = (page) =>
  page.evaluate((parts) => {
    const said = {}
    for (const [part, selector] of Object.entries(parts)) {
      const seen = [...document.querySelectorAll(selector)].filter((one) => {
        if (!one.checkVisibility({ visibilityProperty: true })) return false
        // Under a window, or out of a scrolled row, it says nothing.
        const box = one.getBoundingClientRect()
        const at = document.elementsFromPoint(box.x + box.width / 2, box.y + box.height / 2)
        return at.slice(0, 2).some((top) => one.contains(top))
      })
      if (seen.length > 0)
        said[part] = seen.map((one) => one.getAttribute('aria-label') ?? one.textContent.trim())
    }
    return said
  }, PARTS)

async function find(browser, servers, game) {
  const { page, context, heard, playTo } = await replayed(browser, servers, options.run, game, options)
  const still = heard.filter(({ t }, index) => (heard[index + 1]?.t ?? t) - t >= STILL_MS)
  const found = []
  for (const { t } of still) {
    await playTo(t, 0)
    await page.waitForTimeout(250)
    found.push({ game: game.id, t: t + LOOK_MS, ...(await read(page)) })
  }
  await context.close()
  say(`${game.id}: ${found.length} moments`)
  return found
}

async function show(browser, servers, game, moments) {
  const { page, context, playTo } = await replayed(browser, servers, options.run, game, options)
  for (const { name, t } of moments.toSorted((a, b) => a.t - b.t)) {
    await playTo(t, 5000)
    const file = path.join(options.out, `${name}${options.as}.jpg`)
    await page.screenshot({ path: file, type: 'jpeg', quality: 80 })
    writeFileSync(file.replace(/jpg$/, 'json'), JSON.stringify(await read(page)))
  }
  await context.close()
  say(`${game.id}: ${moments.length} pictures`)
  return []
}

const version = await describe(options.ref, undefined, { fast: true })
if (options.server !== undefined)
  version.serverKey = (await describe(options.server, undefined, { fast: true })).serverKey
const servers = await serve(await build(version, say))
const browser = await chromium.launch(BROWSER)
try {
  const chosen = options.moments === undefined ? null : JSON.parse(readFileSync(options.moments, 'utf8'))
  const played = new Set(
    chosen === null
      ? GAMES.map(({ id }) => id).filter((id) => existsSync(path.join(options.run, id, 'frames.jsonl')))
      : chosen.map(({ game }) => game),
  )
  if (chosen !== null) mkdirSync(options.out, { recursive: true })
  const queue = GAMES.filter(({ id }) => played.has(id))
  const found = []
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let game = queue.shift(); game !== undefined; game = queue.shift()) {
        const { id } = game
        const work =
          chosen === null
            ? find(browser, servers, game)
            : show(
                browser,
                servers,
                game,
                chosen.filter((one) => one.game === id),
              )
        found.push(...(await work.catch((error) => (say(`${id}: ${error.message}`), []))))
      }
    }),
  )
  if (chosen === null) writeFileSync(options.out, found.map((one) => `${JSON.stringify(one)}\n`).join(''))
} finally {
  await browser.close()
  servers.stop()
}
