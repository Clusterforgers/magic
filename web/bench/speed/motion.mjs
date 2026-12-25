/** How evenly things move: the frames of a pointer over the board, a log scrolled, a card dragged and a table at rest. */
import { instrument, locate } from '../lib/page.mjs'
import { seatGame } from '../lib/table.mjs'
import { traced } from './trace.mjs'

/** Starts collecting the page's frame times. */
const watchFrames = (page) =>
  page.evaluate(() => {
    const frames = []
    window.__frames = frames
    const tick = (now) => {
      frames.push(now)
      window.__ticking = requestAnimationFrame(tick)
    }
    window.__ticking = requestAnimationFrame(tick)
  })

const framesSeen = (page) =>
  page.evaluate(() => {
    cancelAnimationFrame(window.__ticking)
    const gaps = window.__frames.slice(1).map((at, index) => at - window.__frames[index])
    return {
      frames: gaps.length,
      over16: gaps.filter((gap) => gap > 17.5).length,
      over33: gaps.filter((gap) => gap > 34).length,
      worst: Math.max(...gaps),
    }
  })

const middleOf = async (locator) => {
  const box = await locator.boundingBox()
  if (box === null) throw new Error('nothing there to move')
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

/** What moves: each answers the work whose frames are counted, after setting the page up for it. */
const MOTIONS = {
  rest: (page) => async () => page.waitForTimeout(1500),
  hover: async (page) => {
    const cards = page.locator('[data-area="own"] button[data-object-id]')
    const first = await middleOf(cards.first())
    const last = await middleOf(cards.last())
    return async () => {
      for (let step = 0; step <= 60; step += 1)
        await page.mouse.move(
          first.x + ((last.x - first.x) * step) / 60,
          first.y + ((last.y - first.y) * step) / 60,
        )
    }
  },
  drag: async (page) => {
    const from = await middleOf(page.locator('[data-area="hand"] button[data-object-id]').first())
    return async () => {
      await page.mouse.move(from.x, from.y)
      await page.mouse.down()
      for (let step = 1; step <= 60; step += 1) await page.mouse.move(from.x + step * 4, from.y - step * 5)
      await page.mouse.move(from.x, from.y)
      await page.mouse.up()
    }
  },
}

/** Runs one motion on a fresh table; answers its frames, shares and counts. */
export async function motion(browser, shape, servers, web, table, name, cpu) {
  const context = await browser.newContext({ ...shape, colorScheme: 'dark' })
  try {
    await context.addInitScript(instrument)
    const page = await context.newPage()
    const cdp = await context.newCDPSession(page)
    const game = await seatGame(servers, { id: name, table })
    await page.goto(game.url.replace(servers.web, web))
    await locate(page, 'css [data-slot="primary-action"]').waitFor({ timeout: 30_000 })
    // Past the pulse of "your turn", so every motion starts from a still table.
    await page.waitForTimeout(6500)
    const work = await MOTIONS[name](page)
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: cpu })
    await watchFrames(page)
    const { own, counts } = await traced(cdp, work)
    const seen = await framesSeen(page)
    for (const seat of [...game.across, game.mine]) seat.close()
    return { ...seen, ...own, ...counts }
  } finally {
    await context.close()
  }
}

/** The names of the motions. */
export const MOTION_NAMES = Object.keys(MOTIONS)
