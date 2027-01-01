/** Walks the pages beside the table: every page at every size, then its controls pressed one after another. */
import { chromium } from '@playwright/test'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { account, answerFrom } from '../lib/account.mjs'
import { listen, look, noticed } from './look.mjs'

const { values: options } = parseArgs({
  options: {
    at: { type: 'string' },
    pages: { type: 'string' },
    out: { type: 'string' },
    sizes: { type: 'string', default: '1400x900,390x844,844x390,700x450' },
    presses: { type: 'string', default: '0' },
    together: { type: 'string', default: '4' },
    seed: { type: 'string', default: '1' },
    state: { type: 'string' },
    alone: { type: 'boolean', default: false },
    // A signed-in player's decks, games and stats answer the pages (`lib/account.mjs`).
    account: { type: 'boolean', default: false },
    theme: { type: 'string', default: 'dark' },
  },
})
const out = path.resolve(options.out)
mkdirSync(out, { recursive: true })
const browser = await chromium.launch({
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
  ignoreDefaultArgs: ['--hide-scrollbars'],
})
const found = new Map()
const queue = options.pages
  .split(',')
  .flatMap((url) => options.sizes.split(',').map((size) => ({ url, size })))
let shots = 0

/** One kind of finding: where it stands, and what a row of a list is called, do not make it another. */
const keyOf = (kind, text) =>
  `${kind}: ${text
    .replace(/base-ui-\S+|_r_\w+_/g, '#')
    .replace(/ ?"[^"]*"/g, kind === 'look' || kind === 'focus lost' ? '' : '$&')
    .replace(/-?\b\d+(\.\d+)?/g, 'N')}`

const random = (seed) => () => {
  seed = (seed * 1664525 + 1013904223) % 4294967296
  return seed / 4294967296
}

async function walk({ url, size }) {
  const [width, height] = size.split('x').map(Number)
  const coarse = Math.min(width, height) < 400
  const context = await browser.newContext({
    viewport: { width, height },
    hasTouch: coarse,
    isMobile: coarse,
    colorScheme: options.theme,
    ...(options.state === undefined ? {} : { storageState: options.state }),
  })
  const page = await context.newPage()
  if (options.account) await answerFrom(page, account())
  let doing = 'opened'
  const note = (kind, text) => {
    // No game server stands behind the development pages: what they ask of it says nothing.
    if (options.alone && /502|Bad Gateway|broken picture/.test(text)) return false
    const key = keyOf(kind, text)
    const at = found.get(key) ?? { count: 0, where: [], text }
    at.count += 1
    if (at.where.length < 4) at.where.push(`${url} ${size} after ${doing}`)
    found.set(key, at)
    return at.count === 1
  }
  await listen(page, note)
  page.on('dialog', (dialog) => void dialog.dismiss().catch(() => undefined))
  const see = async () => {
    const fits = await page.evaluate(() => document.querySelector('[data-slot="table-grid"]') !== null)
    let fresh = false
    for (const one of await look(page, { fits })) fresh = note('look', one) || fresh
    for (const { kind, text } of await noticed(page)) fresh = note(kind, text) || fresh
    if (fresh && shots < 200) {
      shots += 1
      const name = `${String(shots).padStart(3, '0')}.png`
      await page.screenshot({ path: path.join(out, name) }).catch(() => undefined)
      for (const at of found.values()) at.shot ??= name
    }
  }
  try {
    await page.goto(options.at + url, { waitUntil: 'load' })
    await page.waitForLoadState('networkidle', { timeout: 8000 }).catch(() => undefined)
    await page.waitForTimeout(500)
    await see()
    const next = random(Number(options.seed) * 7919 + url.length * 31 + width)
    for (let press = 0; press < Number(options.presses); press += 1) {
      const all = await page
        .locator(
          'button:visible, a[href^="/"]:visible, summary:visible, select:visible, input:visible, [role="tab"]:visible, [role="menuitem"]:visible, [role="option"]:visible',
        )
        .all()
      if (all.length === 0) break
      const one = all[Math.floor(next() * all.length)]
      const label = await one
        .evaluate(
          (e) =>
            `${e.tagName.toLowerCase()} "${(e.getAttribute('aria-label') ?? e.textContent ?? '').trim().slice(0, 40)}"`,
        )
        .catch(() => '')
      doing = `pressing ${label}`
      const box = await one.boundingBox().catch(() => null)
      if (box === null) continue
      const kind = await one
        .evaluate((e) =>
          e.matches('input:not([type=checkbox],[type=radio],[type=file],[type=range])') ? 'text' : '',
        )
        .catch(() => '')
      if (kind === 'text')
        await one
          .fill('Ærøskøbing the Unreasonably Long Name of Somebody', { timeout: 800 })
          .catch(() => undefined)
      else await one.click({ timeout: 800, clickCount: next() < 0.3 ? 2 : 1 }).catch(() => undefined)
      if (next() < 0.1) await page.keyboard.press('Escape')
      await page.waitForTimeout(350)
      await see()
      if (!page.url().startsWith(options.at) || next() < 0.08) {
        doing = `going back from ${page.url().slice(options.at.length, options.at.length + 40)}`
        await page.goBack({ timeout: 3000 }).catch(() => undefined)
        await page.waitForTimeout(350)
        if (!page.url().startsWith(options.at)) await page.goto(options.at + url)
        await see()
      }
    }
  } catch (error) {
    note('walk', error.message.split('\n')[0])
  }
  await context.close()
}
await Promise.all(
  Array.from({ length: Number(options.together) }, async () => {
    for (let one = queue.shift(); one !== undefined; one = queue.shift()) await walk(one)
  }),
)
await browser.close()
const lines = [...found]
  .toSorted((a, b) => b[1].count - a[1].count)
  .map(
    ([key, at]) => `${at.count}\t${key}\t${at.text.slice(0, 160)}\t${at.shot ?? ''}\t${at.where.join(' | ')}`,
  )
writeFileSync(path.join(out, 'found.tsv'), `${lines.join('\n')}\n`)
console.log(`${lines.length} kinds of findings in ${out}/found.tsv`)
