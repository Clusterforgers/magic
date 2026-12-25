/** What a long game leaves in the page's memory: heap, elements and listeners after a collection. */
import { seatGame } from '../lib/table.mjs'

async function held(cdp) {
  // Twice: the first collection runs the finalizers that let go of the rest.
  for (let round = 0; round < 2; round += 1) await cdp.send('HeapProfiler.collectGarbage')
  const { metrics } = await cdp.send('Performance.getMetrics')
  const of = (name) => metrics.find((one) => one.name === name)?.value ?? 0
  return { MB: of('JSHeapUsedSize') / 2 ** 20, nodes: of('Nodes'), listeners: of('JSEventListeners') }
}

/** Goes to `path` inside the app, as a link does. */
const go = (page, path) =>
  page.evaluate((to) => {
    history.pushState({}, '', to)
    dispatchEvent(new PopStateEvent('popstate'))
  }, path)

/** Passes, attacks with nothing and discards what it must until `turns` have passed. */
const playOn = (page, turns) =>
  page.evaluate(async (count) => {
    const turn = () => Number(document.querySelector('[data-turn]:not([data-turn=""])')?.dataset.turn ?? 0)
    const from = turn()
    const stop = performance.now() + 45_000
    while (turn() < from + count && performance.now() < stop) {
      const usable = [...document.querySelectorAll('.decision-home button')].filter((one) => !one.disabled)
      const main = document.querySelector('[data-slot="primary-action"]')
      const answer =
        usable.find((one) => /^(No attack|No block|Confirm)/.test(one.textContent)) ??
        (main !== null && !main.disabled && main.ariaDisabled !== 'true' ? main : null) ??
        document.querySelector('[data-area="hand"] button[data-highlight="legal"]')
      answer?.click()
      await new Promise((resolve) => setTimeout(resolve, 150))
    }
    return turn() - from
  }, turns)

/** Plays `turns` turns at `table`, leaves it, and opens it and leaves it again; what is held at each point. */
export async function memory(context, servers, web, table, turns = 40) {
  const page = await context.newPage()
  const cdp = await context.newCDPSession(page)
  await cdp.send('Performance.enable')
  const game = await seatGame(servers, { id: 'memory', table })
  const url = new URL(game.url)
  const stands = () => page.locator('[data-slot="primary-action"]').waitFor({ timeout: 30_000 })
  await page.goto(`${web}/`)
  await page.waitForTimeout(1500)
  const home = await held(cdp)
  await go(page, url.pathname + url.search + url.hash)
  await stands()
  await page.waitForTimeout(1500)
  const opened = await held(cdp)
  const played = await playOn(page, turns)
  await page.waitForTimeout(1500)
  const after = await held(cdp)
  const left = []
  for (let visit = 0; visit < 3; visit += 1) {
    if (visit > 0) {
      await go(page, url.pathname + url.search + url.hash)
      await stands()
      await page.waitForTimeout(1000)
    }
    await go(page, '/')
    await page.locator('[data-slot="primary-action"]').waitFor({ state: 'detached' })
    await page.waitForTimeout(1500)
    left.push(await held(cdp))
  }
  for (const seat of [...game.across, game.mine]) seat.close()
  await page.close()
  return { turns: played, home, opened, played: after, left: left[0], again: left[1], third: left[2] }
}
