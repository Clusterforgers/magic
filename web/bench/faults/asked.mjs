/**
 * Plays the questions that hold several choices (`flows/once.mjs`) on cards with long names, with a press and with the
 * keys alone, and looks at every step: docs/ui-measure.md, Faults.
 *
 *   node web/bench/faults/asked.mjs --servers <json {web,server,orders,protocol}> --out <dir>
 *     [--sizes 844x390,390x844,1400x900] [--theme light] [--only artifact-and-its-target] [--plain]
 *
 * `<size>-<flow>/` holds a picture of every step and `heard.txt`, what a screen reader is told of each question and of
 * every card it asks for.
 */
import { chromium } from '@playwright/test'
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { BROWSER } from '../evening/replayed.mjs'
import { ONCE } from '../flows/once.mjs'
import { locate } from '../lib/page.mjs'
import { press, reach, stepOf, walk } from '../lib/play.mjs'
import { seatGame } from '../lib/table.mjs'
import { Findings } from './games.mjs'
import { listen, look, noticed } from './look.mjs'

const { values: options } = parseArgs({
  options: {
    servers: { type: 'string' },
    out: { type: 'string' },
    sizes: { type: 'string', default: '844x390,390x844,1400x900' },
    theme: { type: 'string', default: 'light' },
    only: { type: 'string', default: '' },
    plain: { type: 'boolean', default: false },
  },
})
const servers = JSON.parse(readFileSync(options.servers, 'utf8'))

/** Cards with long names that do as little as the short ones of the flows. */
const LONG = options.plain
  ? {}
  : {
      'Hill Giant': 'Impostor of the Sixth Pride',
      'Silvercoat Lion': 'Two-Headed Giant of Foriys',
      'Grizzly Bears': 'Wall of One Thousand Cuts',
      'Sol Ring': "Bucknard's Everfull Purse",
      'Mind Stone': 'Staff of the Flame Magus',
      'Smothering Tithe': 'Circle of Protection: Artifacts',
    }
const long = (text) => Object.entries(LONG).reduce((all, [from, to]) => all.replaceAll(from, to), text)
const names = (one) => (typeof one === 'string' ? long(one) : Array.isArray(one) ? one.map(names) : one)
const dressed = (table) => ({
  ...table,
  seats: table.seats.map((seat) => ({
    ...seat,
    hand: names(seat.hand),
    battlefield: names(seat.battlefield),
  })),
})

const findings = new Findings(path.resolve(options.out))
const browser = await chromium.launch(BROWSER)

/** What a screen reader is told of the question and of the cards it can take. */
const heard = async (page) => {
  const question = await page
    .locator('[data-decision]')
    .evaluateAll(() => [...document.querySelectorAll('[data-decision]')].length)
  const homes = []
  for (let at = 0; at < question; at += 1)
    homes.push(
      await page
        .locator('[data-decision]')
        .nth(at)
        .ariaSnapshot()
        .catch(() => ''),
    )
  const cards = await page.evaluate(() => {
    const words = (ids) =>
      (ids ?? '')
        .split(' ')
        .map((id) => document.getElementById(id)?.textContent ?? '')
        .join(' ')
        .trim()
    return [...document.querySelectorAll('button[data-object-id]')]
      .filter((one) => one.checkVisibility())
      .map(
        (one) =>
          `${one.dataset.highlight ?? '-'}\t${one.getAttribute('aria-label') ?? one.textContent}\t${words(one.getAttribute('aria-describedby'))}${one.getAttribute('aria-pressed') === null ? '' : ` [pressed ${one.getAttribute('aria-pressed')}]`}`,
      )
  })
  const live = await page.evaluate(() =>
    [...document.querySelectorAll('[aria-live], [role="status"], [role="alert"]')]
      .map((one) => one.textContent.trim())
      .filter((text) => text !== ''),
  )
  return [...homes, 'CARDS', ...cards, 'LIVE', ...live].join('\n')
}

async function play(flow, size, keys) {
  const [width, height] = size.split('x').map(Number)
  const touch = !keys && Math.min(width, height) < 400
  const name = `${size}-${flow.id}${keys ? '-keys' : ''}`
  const place = path.join(path.resolve(options.out), name)
  mkdirSync(place, { recursive: true })
  writeFileSync(path.join(place, 'heard.txt'), '')
  const context = await browser.newContext({
    viewport: { width, height },
    hasTouch: touch,
    isMobile: touch,
    colorScheme: options.theme,
    serviceWorkers: 'block',
  })
  const page = await context.newPage()
  let doing = 'the start'
  const where = () => `${name} after ${doing}`
  await listen(page, (kind, text) => findings.add(kind, text, where()), { database: false })
  const game = await seatGame(servers, { ...flow, table: dressed(flow.table) })
  await page.goto(game.url)
  await page.locator('[data-decision-id]').first().waitFor({ state: 'attached', timeout: 15_000 })
  await page.evaluate(() => {
    window.__bench ??= { quietSince: 0 }
  })
  const steps = (flow.ways?.at(-1) ?? flow).steps.map(long)
  const see = async (at) => {
    await page.waitForTimeout(550)
    let fresh = false
    for (const one of await look(page, { fits: true })) fresh = findings.add('look', one, where()) || fresh
    for (const { kind, text } of await noticed(page)) fresh = findings.add(kind, text, where()) || fresh
    if (fresh) await findings.picture(page)
    await page.screenshot({ path: path.join(place, `${at}.png`) })
    appendFileSync(path.join(place, 'heard.txt'), `\n===== ${at} after ${doing}\n${await heard(page)}\n`)
  }
  try {
    await see(0)
    for (const [at, line] of steps.entries()) {
      if (line === 'pass') break
      const step = stepOf(line)
      const spot = locate(page, step.target)
      // A payment that can be made in one way is made at once.
      if (line.startsWith('owed') && !(await spot.isVisible())) continue
      await spot.waitFor({ timeout: 6000 })
      if (keys) {
        const count = await walk(page, spot, step.target, true)
        if (count > 12) findings.add('far', `${count} keys to "${step.target}"`, where())
      } else await press(page, step, await reach(page, spot, step.target), { width, height, touch })
      doing = line
      await see(at + 1)
    }
  } catch (error) {
    findings.add('stuck', error.message.split('\n')[0], where())
    await findings.picture(page)
  } finally {
    await context.close()
    for (const seat of game.across) seat.close()
  }
}

const queue = ONCE.filter(({ id }) => options.only === '' || options.only.split(',').includes(id)).flatMap(
  (flow) => options.sizes.split(',').flatMap((size) => [false, true].map((keys) => [flow, size, keys])),
)
try {
  await Promise.all(
    Array.from({ length: 3 }, async () => {
      for (let next = queue.shift(); next !== undefined; next = queue.shift()) await play(...next)
    }),
  )
  console.log(`${findings.write()} kinds of findings in ${findings.out}/found.tsv`)
} finally {
  await browser.close()
}
