// Goal: a lost connection at a running table says so without covering a life total, a zone or a question of a phone: at 390x844 and 844x390 the notice is one line in the top bar's place, with a mouse or by touch, whether the page still tries or has given up, its buttons are reached and its details open on a press; on a desk it floats under the bar.
import { readFileSync } from 'node:fs'
import path from 'node:path'
import type { Page, WebSocketRoute } from '@playwright/test'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const { lobby } = JSON.parse(
  readFileSync(path.join(import.meta.dirname, '../src/protocol/fixtures/two-player-seat0.json'), 'utf8'),
) as { lobby: { messages: { type: string }[] } }
const played = lobby.messages.slice(
  0,
  lobby.messages.findIndex(({ type }) => type === 'GameOver'),
)

/** A running table whose connection `cut` ends and keeps from coming back. */
async function table(page: Page) {
  let down = false
  let socket: WebSocketRoute | undefined
  await page.routeWebSocket(/\/ws\//, (route) => {
    if (down) return void route.close({ code: 1011 })
    socket = route
    route.onMessage((text) => {
      if ((JSON.parse(String(text)) as { type: string }).type !== 'Join') return
      for (const message of played) route.send(JSON.stringify(message))
    })
  })
  await page.route('**/api/**', (route) => route.fulfill({ status: 404, json: { error: 'not_found' } }))
  await page.goto(`${DEV_WEB_URL}/game/g1#seat=0&token=t`)
  await expect(page.locator('[data-region="bar"]')).toBeVisible()
  return {
    cut: async () => {
      down = true
      await socket?.close({ code: 1011 })
    },
  }
}

/** The parts of the table, but its bar, that the notice covers. */
const covered = (page: Page) =>
  page.evaluate(() => {
    const over = document
      .querySelector('[data-slot="table-notices"] [data-slot="notice-line"]')
      ?.getBoundingClientRect()
    if (over === undefined) return ['no line']
    return [
      ...document.querySelectorAll('[data-region]:not([data-region="bar"]), section[data-seat]'),
    ]
      .filter((part) => {
        const box = part.getBoundingClientRect()
        return (
          box.width > 0 &&
          box.top < over.bottom - 0.5 &&
          box.bottom > over.top &&
          box.left < over.right &&
          box.right > over.left
        )
      })
      .map((part) => part.getAttribute('data-region') ?? part.getAttribute('data-slot') ?? 'pod')
  })

for (const [width, height] of [
  [390, 844],
  [844, 390],
] as const)
  for (const hasTouch of [true, false])
    test.describe(`${width}x${height} ${hasTouch ? 'by touch' : 'with a mouse'}`, () => {
      test.use({ viewport: { width, height }, hasTouch, isMobile: hasTouch })
      test('a lost connection stands in the place of the bar', async ({ page }) => {
        await page.clock.install()
        const { cut } = await table(page)
        await cut()
        await expect(page.getByRole('status').filter({ hasText: 'Connection lost' })).toBeVisible()
        expect(await covered(page)).toEqual([])
        await page.getByRole('button', { name: 'More' }).click()
        await expect(page.getByText('This page will carry on by itself')).toBeVisible()
        await page.getByRole('button', { name: 'Less' }).click()
        await expect(async () => {
          await page.clock.runFor(20_000)
          await expect(page.getByText('Cannot reach the game')).toBeVisible({ timeout: 200 })
        }).toPass()
        expect(await covered(page)).toEqual([])
        await page.getByRole('button', { name: 'Try again now' }).click()
      })
    })

test('on a desk the notice floats under the bar, whole', async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 })
  const { cut } = await table(page)
  await cut()
  await expect(page.getByText('This page will carry on by itself')).toBeVisible()
  await expect(page.locator('[data-slot="notice-line"]')).toHaveCount(0)
})
