/**
 * The moments of `flows/moments.mjs` on one version: a picture of each where the player has to press, and where the right
 * presses stand (docs/ui-measure.md, Moments).
 */
import { chromium } from '@playwright/test'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { PAID_AT_ONCE } from './flows/paid.mjs'
import { build, describe, serve } from './lib/build.mjs'
import { exposed, locate } from './lib/page.mjs'
import { SIZES, play, rooms } from './lib/play.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    out: { type: 'string' },
    only: { type: 'string' },
    sizes: { type: 'string' },
  },
})
if (options.ref === undefined || options.out === undefined)
  throw new Error(
    'usage: node web/bench/moments.mjs --ref <ref> --out <dir> [--only ids] [--sizes 390x844,…]',
  )
const { MOMENTS, PAID } = await import('./flows/moments.mjs')
const only = options.only?.split(',')
const wanted = MOMENTS.filter((one) => only === undefined || only.includes(one.id))
const version = await describe(options.ref)
const atOnce =
  spawnSync('git', ['merge-base', '--is-ancestor', PAID_AT_ONCE, version.commit], {
    cwd: import.meta.dirname,
  }).status === 0
const servers = await serve(await build(version, console.log))
const browser = await chromium.launch({
  executablePath:
    process.env.CHROMIUM_PATH ??
    (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined),
})
mkdirSync(options.out, { recursive: true })
const taken = []
const jobs = wanted.flatMap((moment) =>
  (options.sizes?.split(',') ?? [moment.size]).map((name) => ({
    moment,
    size: SIZES.find((one) => one.name === name),
  })),
)
await Promise.all(
  Array.from({ length: 3 }, async () => {
    const room = rooms(browser)
    for (let job = jobs.shift(); job !== undefined; job = jobs.shift()) {
      const { moment, size } = job
      const before = (moment.steps ?? []).flatMap((step) =>
        step === PAID ? (atOnce ? [] : [PAID.replace(/ once$/, '')]) : [step],
      )
      const picture = `${moment.id}-${size.name}.png`
      const boxes = []
      let there = false
      const shots = async (page, step) => {
        if (step === 'failed' && !there)
          await page.screenshot({ path: path.join(options.out, `failed-${picture}`) })
        if (step !== before.length || there) return
        // The next question may still be on its way: the first of the right presses says that it is there.
        const targets = moment.press.map((one) => locate(page, one))
        const until = Date.now() + 5000
        while (Date.now() < until) {
          for (const target of targets) if (await target.isVisible().catch(() => false)) there = true
          if (there) break
          await page.waitForTimeout(100)
        }
        if (!there) return
        await page.waitForTimeout(700)
        for (const target of targets) {
          const at = await target.evaluate(exposed, undefined, { timeout: 500 }).catch(() => null)
          if (at !== null) boxes.push(at.box)
        }
        await page.screenshot({ path: path.join(options.out, picture) })
        throw new Error('there')
      }
      const flow = { ...moment, done: () => false, fewest: {}, kinds: [], asks: /./ }
      const way = { name: 'path', steps: [...before, moment.press[0]] }
      const found = await play(room, servers, flow, way, size, { shots }).catch((error) => ({
        failure: error.message,
      }))
      if (!there || boxes.length === 0)
        console.log(`${moment.id} ${size.name}: ${found.failure} | ${found.there ?? ''}`)
      else taken.push({ id: moment.id, size: size.name, picture, boxes })
    }
  }),
)
writeFileSync(path.join(options.out, 'moments.json'), JSON.stringify(taken, null, 1))
console.log(`${taken.length} pictures in ${options.out}`)
await browser.close()
servers.stop()
process.exit(0)
