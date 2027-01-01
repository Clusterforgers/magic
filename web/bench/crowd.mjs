/**
 * How the table page takes a crowd of tokens (docs/performance.md, Crowds): the development table with so many equal tokens
 * more for the viewer, timed from the change of the view to the second frame after it.
 *
 *   node web/bench/crowd.mjs --url <address of a dev server> [--sizes 100,300,1000,3000] [--repeats 3] [--mixed]
 *
 * `--mixed` gives every token a damage of its own among ten, so they stand in more than one pile.
 */
import { chromium } from '@playwright/test'
import { existsSync } from 'node:fs'
import { parseArgs } from 'node:util'

const { values: options } = parseArgs({
  options: {
    url: { type: 'string' },
    sizes: { type: 'string', default: '100,300,1000,3000' },
    repeats: { type: 'string', default: '3' },
    mixed: { type: 'boolean', default: false },
  },
})
if (!options.url) throw new Error('usage: crowd.mjs --url <address>')

const browser = await chromium.launch({
  executablePath:
    process.env.CHROMIUM_PATH ??
    (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined),
})

/** Runs in the page: brings `size` tokens, has one and then all of them tapped, and times each. */
async function measure({ size, mixed }) {
  const root = document.getElementById('root')
  const key = Object.keys(root).find((name) => name.startsWith('__reactContainer'))
  const isStore = (value) => typeof value?.getState === 'function' && value.getState()?.view?.battlefield
  let store = null
  const fibers = [root[key].stateNode.current]
  while (store === null && fibers.length > 0) {
    const fiber = fibers.pop()
    const value = fiber.memoizedProps?.value
    if (isStore(value?.session?.store)) store = value.session.store
    if (fiber.sibling) fibers.push(fiber.sibling)
    if (fiber.child) fibers.push(fiber.child)
  }
  if (store === null) throw new Error('no table store on the page')
  const frame = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
  const shown = (view) => ({
    view,
    objectsById: Object.fromEntries(view.objects.map((one) => [one.id, one])),
  })
  const timed = async (change) => {
    await frame()
    const begun = performance.now()
    store.setState(shown(change(store.getState().view)))
    await frame()
    return Math.round(performance.now() - begun)
  }
  const { view } = store.getState()
  const mine = (one) =>
    one.zone === 'Battlefield' && one.controller === view.viewer && one.types.includes('Creature')
  const pattern = view.objects.find(mine)
  const first = 1_000_000
  const tokens = Array.from({ length: size }, (_, at) => ({
    ...pattern,
    id: first + at,
    name: 'Faerie Dragon',
    kind: 'Token',
    attachments: undefined,
    permanent: { ...pattern.permanent, tapped: false, damage: mixed ? at % 10 : 0 },
  }))
  const tapped = (one) => ({ ...one, permanent: { ...one.permanent, tapped: true } })
  const arrive = await timed((now) => ({
    ...now,
    objects: [...now.objects, ...tokens],
    battlefield: {
      count: now.battlefield.count + size,
      cards: [...now.battlefield.cards, ...tokens.map((token) => token.id)],
    },
  }))
  const turn = (which) => (now) => ({
    ...now,
    objects: now.objects.map((one) => (which(one) ? tapped(one) : one)),
  })
  const one = await timed(turn((object) => object.id === first))
  const all = await timed(turn((object) => object.id >= first))
  return { arrive, one, all, elements: document.querySelectorAll('*').length }
}

const median = (values) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)]
console.log('tokens | arrive ms | one taps ms | all tap ms | elements')
for (const size of options.sizes.split(',').map(Number)) {
  const runs = []
  for (let run = 0; run < Number(options.repeats); run += 1) {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, reducedMotion: 'reduce' })
    await page.goto(`${options.url}/dev/table?seats=4`)
    await page.waitForSelector('[data-object-id]', { timeout: 60_000 })
    await page.waitForTimeout(500)
    runs.push(await page.evaluate(measure, { size, mixed: options.mixed }))
    await page.close()
  }
  const of = (name) => median(runs.map((run) => run[name]))
  console.log([size, of('arrive'), of('one'), of('all'), of('elements')].join(' | '))
}
await browser.close()
