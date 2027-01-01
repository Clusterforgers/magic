/**
 * Walks the pages beside the table by keyboard alone: Tab from the top to the end and back round, and at every stop
 * whether the focus can be seen, stands in the window, is covered, has a name, and goes the way the page reads.
 * Then every menu and window of the page: it takes the focus, and Escape gives it back.
 *
 *   node web/bench/faults/keys.mjs --at <web> --out <dir> [--pages /,/decks] [--sizes 1400x900,700x450]
 */
import { chromium } from '@playwright/test'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { BROWSER } from '../evening/replayed.mjs'
import { account, answerFrom } from '../lib/account.mjs'

const { values: options } = parseArgs({
  options: {
    at: { type: 'string' },
    out: { type: 'string' },
    pages: {
      type: 'string',
      default:
        '/,/new,/join,/games,/decks,/precons,/stats,/learn,/feedback,/settings,/login,/dev/lobby,/dev/builder?deck=mixed,/dev/precons,/dev/replay?game=long',
    },
    sizes: { type: 'string', default: '1400x900' },
    theme: { type: 'string', default: 'dark' },
  },
})
/** The most stops one page is walked for: a longer list says so. */
const MOST = 90
/** The most windows and menus of one page that are opened. */
const OPENED = 12
/** Pages walked at once. */
const TOGETHER = 4
const out = path.resolve(options.out)
mkdirSync(out, { recursive: true })
const browser = await chromium.launch(BROWSER)

/** What holds the focus: its name, its box, and what lies over its middle. */
function focused() {
  const one = document.activeElement
  if (one === null || one === document.body) return null
  const { left, top, width, height } = one.getBoundingClientRect()
  // A link that fills its card draws the ring around the card.
  const ring = (one.closest('li, article') ?? one).getBoundingClientRect()
  const at = document.elementFromPoint(left + width / 2, top + height / 2)
  const by = one.getAttribute('aria-labelledby')
  const named =
    one.getAttribute('aria-label') ??
    (by === null ? null : document.getElementById(by.split(' ')[0])?.textContent) ??
    one.labels?.[0]?.textContent ??
    one.textContent ??
    ''
  window.__stops ??= new Map()
  const known = window.__stops.get(one)
  if (known === undefined) window.__stops.set(one, window.__stops.size)
  return {
    known: known !== undefined,
    tag: one.tagName.toLowerCase(),
    role: one.getAttribute('role') ?? '',
    name: (named.trim() || one.getAttribute('title') || one.getAttribute('placeholder') || '')
      .replaceAll(/\s+/g, ' ')
      .slice(0, 60),
    box: { left, top, width, height },
    ring: { left: ring.left, top: ring.top, width: ring.width, height: ring.height },
    // A page's own scroller counts: what stands higher in the page comes first.
    order: top + scrollY,
    inside:
      top >= -1 && left >= -1 && top + Math.min(height, innerHeight) <= innerHeight + 1 && left < innerWidth,
    covered: at !== null && !one.contains(at) && !at.contains(one) && at.closest('label')?.control !== one,
    over: at?.closest('[data-slot],[role],[aria-label]')?.outerHTML.slice(0, 90) ?? '',
  }
}

const found = []
async function walk({ url, size }) {
  const [width, height] = size.split('x').map(Number)
  const context = await browser.newContext({ viewport: { width, height }, colorScheme: options.theme })
  const page = await context.newPage()
  await answerFrom(page, account())
  await page.goto(options.at + url, { waitUntil: 'load' })
  await page.waitForLoadState('networkidle', { timeout: 5000 }).catch(() => undefined)
  await page.waitForTimeout(400)
  const stops = []
  const note = (kind, stop, more = '') =>
    found.push([url, size, kind, stop === null ? '' : `${stop.tag} "${stop.name}"`, more].join('\t'))
  let shots = 0
  const picture = async (stop) => {
    shots += 1
    const file = `${url.replaceAll(/\W+/g, '-')}-${size}-${shots}.png`
    if (shots <= 6) await page.screenshot({ path: path.join(out, file) })
    note('picture', stop, file)
  }
  for (let step = 0; step < MOST; step += 1) {
    await page.keyboard.press('Tab')
    await page.waitForTimeout(60)
    const stop = await page.evaluate(focused)
    if (stop === null) break
    if (stop.known) {
      if (step - stops.length > 2) break
      if (stops.at(-1)?.name === stop.name) note('trap', stop, `after ${stops.length} stops`)
      break
    }
    const before = stops.at(-1)
    stops.push(stop)
    if (stop.name === '') note('no name', stop)
    if (!stop.inside) {
      note('out of the window', stop, JSON.stringify(stop.box))
      await picture(stop)
      continue
    }
    if (stop.covered) {
      note('covered', stop, stop.over)
      await picture(stop)
    }
    if (before !== undefined && stop.order < before.order - 120 && stop.box.left <= before.box.left)
      note('goes back up', stop, `after "${before.name}"`)
    // The same place without the focus: a stop nobody can see looks alike.
    const { left, top } = stop.ring
    const x = Math.max(0, left - 8)
    const y = Math.max(0, top - 8)
    const clip = {
      x,
      y,
      width: Math.max(1, Math.min(stop.ring.width + 16, width - x)),
      height: Math.max(1, Math.min(stop.ring.height + 16, height - y)),
    }
    const lit = await page.screenshot({ clip, animations: 'disabled' })
    await page.evaluate(() => {
      window.__was = document.activeElement
      window.__was.blur()
    })
    const dark = await page.screenshot({ clip, animations: 'disabled' })
    await page.evaluate(() => window.__was.focus({ focusVisible: true, preventScroll: true }))
    if (lit.equals(dark)) {
      note('focus not seen', stop)
      await picture(stop)
    }
  }
  // What opens over the page takes the focus and gives it back on Escape.
  const openers = await page.locator('[aria-haspopup]:visible:enabled').all()
  for (const opener of openers.slice(0, OPENED)) {
    const name = await opener.evaluate((one) =>
      (one.getAttribute('aria-label') ?? one.textContent ?? '').trim(),
    )
    const stop = { tag: 'opener', name: name.slice(0, 60) }
    if (!(await opener.evaluate((one) => (one.focus(), document.activeElement === one)))) continue
    await page.keyboard.press('Enter')
    await page.waitForTimeout(350)
    const over = await page.evaluate(() => {
      const box = document.activeElement?.closest(
        '[role="dialog"],[role="alertdialog"],[role="menu"],[role="listbox"]',
      )
      return box === null || box === undefined ? null : (box.getAttribute('role') ?? '')
    })
    if (over === null) {
      note('opens without the focus', stop)
      await picture(stop)
    }
    await page.keyboard.press('Escape')
    await page.waitForTimeout(350)
    if (!(await opener.evaluate((one) => document.activeElement === one).catch(() => false))) {
      note(
        'focus not given back',
        stop,
        await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 90)),
      )
      await picture(stop)
    }
  }
  if (stops.length === MOST) note('long', stops.at(-1), `${MOST} stops and more`)
  writeFileSync(
    path.join(out, `${url.replaceAll(/\W+/g, '-')}-${size}.txt`),
    `${stops.map(({ tag, role, name }, at) => `${at + 1}\t${tag}\t${role}\t${name}`).join('\n')}\n`,
  )
  await context.close()
}

const queue = options.pages
  .split(',')
  .flatMap((url) => options.sizes.split(',').map((size) => ({ url, size })))
await Promise.all(
  Array.from({ length: TOGETHER }, async () => {
    for (let one = queue.shift(); one !== undefined; one = queue.shift())
      await walk(one).catch((error) =>
        found.push([one.url, one.size, 'walk', error.message.split('\n')[0], ''].join('\t')),
      )
  }),
)
await browser.close()
writeFileSync(path.join(out, 'found.tsv'), `${found.join('\n')}\n`)
console.log(`${found.length} findings in ${out}/found.tsv`)
