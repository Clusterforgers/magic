/** Compares two versions of the interface, or measures one: docs/ui-measure.md. */
import { chromium } from '@playwright/test'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { build, describe, serve } from './lib/build.mjs'
import { SIZES, play, rooms, waysOf } from './lib/play.mjs'
import { write } from './lib/report.mjs'

const HERE = import.meta.dirname
/** Pages played at once: one for each core, so the browser has room. */
const WORKERS = 4

const { values: options } = parseArgs({
  options: {
    a: { type: 'string' },
    b: { type: 'string' },
    'patch-b': { type: 'string' },
    out: { type: 'string' },
    only: { type: 'string' },
    flows: { type: 'string' },
    repeats: { type: 'string', default: '1' },
    pictures: { type: 'boolean', default: true },
  },
  allowNegative: true,
})
if (options.a === undefined)
  throw new Error('usage: node web/bench/run.mjs --a <ref> [--b <ref>] (docs/ui-measure.md)')

const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)
const axe = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8')

/** What axe-core faults on the page now, by rule. */
async function audit(page) {
  await page.evaluate(axe)
  return page.evaluate(async () => {
    const found = await window.axe.run(document, {
      runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'],
      resultTypes: ['violations'],
    })
    return found.violations.map((one) => ({ id: one.id, count: one.nodes.length }))
  })
}

async function flowsToPlay() {
  const files =
    options.flows === undefined
      ? ['flows/table.mjs', 'flows/screens.mjs'].map((file) => path.join(HERE, file))
      : [path.resolve(options.flows)]
  const all = (await Promise.all(files.map((file) => import(file)))).flatMap(
    (module) => Object.values(module).find(Array.isArray) ?? [],
  )
  const only = options.only?.split(',')
  return only === undefined ? all : all.filter((flow) => only.includes(flow.id))
}

const contains = (commit) => (since) =>
  spawnSync('git', ['-C', HERE, 'merge-base', '--is-ancestor', since, commit]).status === 0

const started = Date.now()
const versions = [
  { ref: options.a },
  ...(options.b === undefined ? [] : [{ ref: options.b, patch: options['patch-b'] }]),
]
for (const [index, one] of versions.entries()) {
  Object.assign(one, await describe(one.ref, one.patch), { side: 'ab'[index] })
  one.label = one.patch === undefined ? one.ref : `${one.ref} + ${path.basename(one.patch)}`
  one.built = await build(one, say)
}
const flows = await flowsToPlay()
// A squashed branch leaves its commits behind: a way that names one is played on no version, and the old way is measured.
const holders = ['HEAD', ...versions.map((one) => one.commit)].map(contains)
const lost = flows.flatMap((flow) =>
  (flow.ways ?? [])
    .flatMap((way) => [way.since, way.until])
    .filter((commit) => commit !== undefined && !holders.some((holds) => holds(commit)))
    .map((commit) => `${flow.id}: ${commit}`),
)
if (lost.length > 0)
  throw new Error(
    `these ways name a commit neither version nor HEAD holds:\n${[...new Set(lost)].join('\n')}`,
  )
const out = path.resolve(
  options.out ?? path.join(HERE, 'out', versions.map((one) => one.label.replace(/[^\w.-]+/g, '_')).join('-')),
)
rmSync(path.join(out, 'pictures'), { recursive: true, force: true })
mkdirSync(path.join(out, 'pictures'), { recursive: true })
const servers = []
const browser = await chromium.launch({
  executablePath:
    process.env.CHROMIUM_PATH ??
    (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined),
})
try {
  for (const one of versions) servers.push(await serve(one.built))
  say(`ready after ${Math.round((Date.now() - started) / 1000)} s; ${flows.length} flows`)
  const repeats = Number(options.repeats)
  const results = flows.map(({ id, goal, asks, weight, fewest, kinds }) => ({
    id,
    goal,
    asks: String(asks),
    weight,
    fewest,
    kinds,
    plays: Object.fromEntries(SIZES.map((size) => [size.name, { a: [], b: [] }])),
  }))
  /** The best way a version has through a flow: every way is played, the one with the least expert time is kept. */
  const best = async (room, flow, version, size, repeat) => {
    const ways = waysOf(flow, contains(version.commit))
    let kept
    for (const way of ways) {
      const pictures = options.pictures && repeat === 0
      const shots = async (page, step) => {
        if (pictures && (step === 0 || step === 'failed' || step === 'end'))
          await page.screenshot({
            path: path.join(
              out,
              'pictures',
              `${flow.id}-${size.name}-${version.side}-${step === 0 ? 'start' : step}.png`,
            ),
          })
      }
      const again = { shots, inspect: repeat === 0 ? audit : undefined }
      const at = servers['ab'.indexOf(version.side)]
      const found = await play(room, at, flow, way, size, again).catch((error) => ({
        ok: false,
        failure: `start: ${error.message}`,
        steps: [],
        errors: [],
      }))
      if (found.start !== undefined && way.steps.length > 0) found.way = way.name
      if (kept === undefined || (found.ok && (!kept.ok || found.time < kept.time))) kept = found
    }
    return kept ?? { ok: false, failure: 'this version has no way through the flow', steps: [], errors: [] }
  }
  // The plays of one pair follow each other in one worker, the first of them alternating.
  const queue = []
  for (let repeat = 0; repeat < repeats; repeat += 1)
    for (const [index, flow] of flows.entries())
      for (const size of SIZES) queue.push({ repeat, index, flow, size })
  await Promise.all(
    Array.from({ length: WORKERS }, async () => {
      const room = rooms(browser)
      for (let job = queue.shift(); job !== undefined; job = queue.shift()) {
        const { repeat, index, flow, size } = job
        for (const version of (index + repeat) % 2 === 0 ? versions : versions.toReversed())
          results[index].plays[size.name][version.side][repeat] = await best(
            room,
            flow,
            version,
            size,
            repeat,
          )
      }
    }),
  )
  if (options.b !== undefined && options.pictures) await sideBySide(results)
  const run = {
    versions: versions.map(({ label, commit, date }) => ({ label, commit, date })),
    sizes: SIZES,
    repeats,
    partial: options.only !== undefined || options.flows !== undefined,
    flows: results,
  }
  writeFileSync(path.join(out, 'run.json'), JSON.stringify(run))
  writeFileSync(path.join(out, 'report.md'), write(run))
  const failed = results.flatMap((flow) =>
    SIZES.flatMap((size) =>
      versions.flatMap(({ side }) =>
        flow.plays[size.name][side]
          .filter((one) => !one.ok)
          .map((one) => `${flow.id} ${size.name} ${side}: ${one.failure.split('\n')[0]}`),
      ),
    ),
  )
  say(
    `${out}/report.md after ${Math.round((Date.now() - started) / 1000)} s; ${failed.length} plays not finished`,
  )
  for (const line of failed) say(`  ${line}`)
} finally {
  await browser.close()
  for (const one of servers) one.stop()
}

/** One picture of the start and one of the end of every flow, A on the left and B on the right. */
async function sideBySide(results) {
  const page = await browser.newPage()
  const picture = (name) => {
    const file = path.join(out, 'pictures', name)
    return existsSync(file) ? `data:image/png;base64,${readFileSync(file).toString('base64')}` : ''
  }
  for (const flow of results)
    for (const size of SIZES) {
      await page.setViewportSize({ width: 2 * size.width + 24, height: size.height * 2 + 24 })
      const cells = ['start', 'end'].flatMap((when) =>
        ['a', 'b'].map(
          (side) =>
            `<img width=${size.width} height=${size.height} src="${picture(`${flow.id}-${size.name}-${side}-${when}.png`)}">`,
        ),
      )
      await page.setContent(
        `<body style="margin:0;background:#fff"><div style="display:grid;grid-template-columns:repeat(2,${size.width}px);gap:24px">${cells.join('')}</div>`,
      )
      await page.screenshot({
        path: path.join(out, 'pictures', `${flow.id}-${size.name}.jpg`),
        type: 'jpeg',
        quality: 60,
      })
    }
  await page.close()
}
