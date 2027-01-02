/**
 * What a player knows as their own turn begins again: docs/ui-measure.md, Since your last turn. A round is what the others
 * did between two turns of the player in a recorded evening; any version of the page shows it at the pace it was played.
 *
 *   node web/bench/evening/since.mjs --run <evening dir> --out <rounds.json>                      # the rounds and what was true
 *   node web/bench/evening/since.mjs --run <evening dir> --rounds <rounds.json> --ref <commit> --out <dir> [--sizes 1400,390]
 *     [--only game-1-3,boss-390-2] [--together 4] [--reduced] [--light]
 *
 * The second takes `GLANCES` pictures spread over the round and one at each of `STANDS` into the player's turn, before
 * their first play, and writes beside each what the page says of the round.
 */
import { chromium } from '@playwright/test'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from '../lib/build.mjs'
import { GAMES } from './decks.mjs'
import { BROWSER, linesOf, replayed } from './replayed.mjs'
import { roundsOf } from './sinceTruth.mjs'

/** How many pictures a reader gets of the others' turns, and when in their own (ms after its first question). */
const GLANCES = 6
const STANDS = [700, 3700, 7000]

/** The parts of the page that tell of the round. */
const SAYS = {
  strip: '[data-slot=turn-ticker]',
  note: '[data-slot=stack-note]',
  recap: '[data-slot=recap]',
  log: '[data-kind=since]',
}

const { values: options } = parseArgs({
  options: {
    run: { type: 'string' },
    rounds: { type: 'string' },
    ref: { type: 'string' },
    server: { type: 'string' },
    out: { type: 'string' },
    sizes: { type: 'string', default: '1400,390' },
    only: { type: 'string' },
    together: { type: 'string', default: '4' },
    light: { type: 'boolean', default: false },
    reduced: { type: 'boolean', default: false },
  },
})
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

const read = (page) =>
  page.evaluate((parts) => {
    const said = {}
    for (const [part, selector] of Object.entries(parts)) {
      const seen = [...document.querySelectorAll(selector)].filter((one) =>
        one.checkVisibility({ visibilityProperty: true }),
      )
      if (seen.length > 0) said[part] = seen.map((one) => one.textContent.trim())
    }
    return said
  }, SAYS)

/** The rounds of one game at one size, in their order on one page. */
async function show(browser, servers, game, size, rounds) {
  const { page, context, playTo } = await replayed(browser, servers, options.run, { ...game, size }, options)
  if (options.reduced) await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const round of rounds.toSorted((a, b) => a.from - b.from)) {
    const shot = async (at) => {
      const name = `${round.id}-${size}-${at}`
      await page.screenshot({ path: path.join(options.out, `${name}.jpg`), type: 'jpeg', quality: 80 })
      writeFileSync(path.join(options.out, `${name}.json`), JSON.stringify(await read(page)))
    }
    await playTo(round.from, 0)
    const every = (round.at - round.from) / (GLANCES + 1)
    for (let glance = 1; glance <= GLANCES; glance += 1) {
      await playTo(round.from + every * glance, every)
      await shot(glance)
    }
    await playTo(round.at, every)
    const began = Date.now()
    for (const [index, wait] of STANDS.entries()) {
      await page.waitForTimeout(Math.max(0, began + wait - Date.now()))
      await shot(GLANCES + 1 + index)
    }
  }
  await context.close()
  say(`${game.id} at ${size}: ${rounds.length} rounds`)
}

if (options.rounds === undefined) {
  const found = GAMES.filter(({ id }) => existsSync(path.join(options.run, id, 'frames.jsonl'))).flatMap(
    (game) => roundsOf(game, linesOf(path.join(options.run, game.id, 'frames.jsonl'))),
  )
  writeFileSync(options.out, JSON.stringify(found, null, 1))
  say(`${found.length} rounds`)
} else {
  const wanted = options.only?.split(',')
  const rounds = JSON.parse(readFileSync(options.rounds, 'utf8')).filter(
    ({ id }) => wanted === undefined || wanted.includes(id),
  )
  const version = await describe(options.ref, undefined, { fast: true })
  if (options.server !== undefined)
    version.serverKey = (await describe(options.server, undefined, { fast: true })).serverKey
  const servers = await serve(await build(version, say))
  const browser = await chromium.launch(BROWSER)
  try {
    mkdirSync(options.out, { recursive: true })
    const queue = options.sizes.split(',').flatMap((size) =>
      GAMES.flatMap((game) => {
        const own = rounds.filter((round) => round.game === game.id)
        return own.length === 0 ? [] : [{ game, size: Number(size), own }]
      }),
    )
    await Promise.all(
      Array.from({ length: Number(options.together) }, async () => {
        for (let next = queue.shift(); next !== undefined; next = queue.shift()) {
          const { game, size, own } = next
          await show(browser, servers, game, size, own).catch((error) => say(`${game.id}: ${error.message}`))
        }
      }),
    )
  } finally {
    await browser.close()
    servers.stop()
  }
}
