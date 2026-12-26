/** Pictures of the moments of `flows/happened.mjs` on one version, for fresh readers (docs/ui-measure.md, What happened). */
import { chromium } from '@playwright/test'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { HAPPENED } from './flows/happened.mjs'
import { build, describe, serve } from './lib/build.mjs'
import { locate } from './lib/page.mjs'
import { SIZES, open, rooms } from './lib/play.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    out: { type: 'string' },
    only: { type: 'string' },
    sizes: { type: 'string', default: '1280x720,390x844' },
  },
})
if (options.ref === undefined || options.out === undefined)
  throw new Error('usage: node web/bench/happened.mjs --ref <ref> --out <dir> [--only ids] [--sizes …]')
/** The longest a moment may take to come, in ms, and the pause between two presses. */
const COMES_MS = 25_000
const PRESS_MS = 700

const only = options.only?.split(',')
const jobs = HAPPENED.filter((one) => only === undefined || only.includes(one.id)).flatMap((moment) =>
  options.sizes.split(',').map((name) => ({ moment, size: SIZES.find((one) => one.name === name) })),
)
const servers = await serve(await build(await describe(options.ref), console.log))
const browser = await chromium.launch({
  executablePath:
    process.env.CHROMIUM_PATH ??
    (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined),
})
mkdirSync(options.out, { recursive: true })

/** Plays `moment` with the main button until it is there; says whether it came. */
async function comes(page, moment) {
  for (const press of moment.press ?? []) await locate(page, press).click({ timeout: 8000 })
  const target = locate(page, moment.there)
  const main = page.locator('[data-slot="primary-action"]').first()
  for (const until = Date.now() + COMES_MS; Date.now() < until;) {
    if (await target.isVisible().catch(() => false)) return true
    if (await main.isEnabled({ timeout: 200 }).catch(() => false))
      await main.click({ timeout: 1000 }).catch(() => undefined)
    await page.waitForTimeout(PRESS_MS)
  }
  return false
}

const taken = []
await Promise.all(
  Array.from({ length: 3 }, async () => {
    const room = rooms(browser)
    for (let job = jobs.shift(); job !== undefined; job = jobs.shift()) {
      const { moment, size } = job
      const picture = `${moment.id}-${size.name}.png`
      let page = null
      try {
        const opened = await open(room, servers, moment, size)
        page = opened.page
        const there = await comes(page, moment)
        if (there && size.name === '390x844')
          for (const press of moment.touch ?? []) await locate(page, press).click({ timeout: 8000 })
        await page.waitForTimeout(moment.after ?? 1500)
        await page.screenshot({ path: path.join(options.out, there ? picture : `failed-${picture}`) })
        if (there)
          taken.push({ id: moment.id, size: size.name, picture, ask: moment.ask, right: moment.right })
        else console.log(`${moment.id} ${size.name}: it never came`)
        for (const seat of opened.seen.across) seat.close()
      } catch (error) {
        console.log(`${moment.id} ${size.name}: ${error.message.split('\n')[0]}`)
      }
      await page?.close()
    }
  }),
)
writeFileSync(path.join(options.out, 'happened.json'), JSON.stringify(taken, null, 1))
console.log(`${taken.length} pictures in ${options.out}`)
await browser.close()
servers.stop()
process.exit(0)
