// Goal: a table nobody touches changes nothing: after a load or a resize every layout, from two to six seats, in teams and in a boss fight, with 3 to 40 permanents a seat and with seats that left, with and without a question open, comes to rest and then keeps every box and card size on every frame for two seconds, from 1000x600 to 1920x1080, at browser zooms of 90 to 150 % and with drawn scroll bars.
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

// A headless browser hides its scroll bars; drawn ones take width, which is one more way for a table to answer itself.
test.use({
  launchOptions: { executablePath: process.env.CHROMIUM_PATH, ignoreDefaultArgs: ['--hide-scrollbars'] },
})

/** Past the 800 ms in which a board fits afresh after a resize (`RESIZE_SETTLE_MS`), in ms. */
const SETTLE_MS = 1200
/** How long a table at rest is watched, in ms. */
const WATCH_MS = 2000

/** Windows with the browser zoom they are looked at with. The first two are where a pod of one line and of two traded places. */
const WINDOWS = [
  [1280, 720, 1],
  [1000, 840, 1],
  [1680, 720, 1],
  [1000, 600, 1],
  [1400, 900, 0.9],
  [1600, 1000, 1.25],
  [1920, 1080, 1.5],
] as const

const TABLES = [
  'seats=2&permanents=5',
  'seats=2&permanents=40&prompt=priority',
  'seats=3&permanents=5',
  'seats=3&mode=focus&permanents=20',
  'seats=4&permanents=3',
  'seats=4&permanents=5&prompt=priority',
  'seats=4&permanents=12',
  'seats=4&permanents=40',
  'seats=4&alone=1&permanents=5',
  'seats=4&mode=focus&permanents=12',
  'seats=4&teams=2v2&permanents=5',
  'seats=4&teams=2hg&permanents=5',
  'seats=4&boss=1&permanents=8',
  'seats=5&mode=grid&permanents=5',
  'seats=6&mode=grid&permanents=20',
  'seats=6&permanents=20',
] as const

/** The boxes and card sizes of the table that differ from one frame to the next within `ms` milliseconds. */
function changes(page: Page, ms: number): Promise<string[]> {
  return page.evaluate(
    (time) =>
      new Promise<string[]>((resolve) => {
        const look = (): Map<string, string> => {
          const boxes = document.querySelectorAll<HTMLElement>(
            '[data-area], section[data-seat], [data-battlefield-seat], [data-slot="battlefield-zone"], [data-lane], [data-region]',
          )
          return new Map(
            [...boxes].map((box, index) => {
              const { area, seat, lane, region, slot } = box.dataset
              const card = lane === undefined ? null : box.firstElementChild
              const width = card === null ? '' : getComputedStyle(card).getPropertyValue('--card-w')
              return [
                `${index} ${area ?? region ?? lane ?? slot ?? seat ?? 'board'}`,
                `${box.offsetLeft},${box.offsetTop} ${box.offsetWidth}x${box.offsetHeight} ${width}`,
              ]
            }),
          )
        }
        const seen = new Set<string>()
        let last = look()
        const until = performance.now() + time
        const frame = (): void => {
          const now = look()
          for (const [name, box] of now)
            if (last.get(name) !== box) seen.add(`${name}: ${last.get(name) ?? 'none'} to ${box}`)
          last = now
          if (performance.now() < until) requestAnimationFrame(frame)
          else resolve([...seen].slice(0, 12))
        }
        requestAnimationFrame(frame)
      }),
    ms,
  )
}

for (const table of TABLES) {
  test(`the table ?${table} rests`, async ({ browser }) => {
    // One page for each window, all watched at once: each loads at its size, as a player's does.
    const moved = await Promise.all(
      WINDOWS.map(async ([width, height, zoom]) => {
        // A browser zoom is fewer CSS px in the same window and as many more device px to each.
        const context = await browser.newContext({
          viewport: { width: Math.round(width / zoom), height: Math.round(height / zoom) },
          deviceScaleFactor: zoom,
        })
        const page = await context.newPage()
        await page.goto(`${DEV_WEB_URL}/dev/table?${table}`)
        await page.locator('[data-battlefield-seat]').first().waitFor({ state: 'attached' })
        await page.waitForTimeout(SETTLE_MS)
        // A page that is still loading its pictures on a busy machine gets one more look; a loop never rests.
        const first = await changes(page, WATCH_MS)
        const what = first.length === 0 ? first : await changes(page, WATCH_MS)
        return what.map((change) => `${width}x${height} at ${zoom}: ${change}`)
      }),
    )
    expect(moved.flat()).toEqual([])
  })
}
