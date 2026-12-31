// Goal: pressed by the keyboard, "Retry" on a page that could not load leaves the focus at its place on the page while the list loads and once it has, on a desk, a phone and a phone on its side, and Tab goes on from there.
import { expect, test } from './test'
import { account, answerFrom } from '../bench/lib/account.mjs'
import { DEV_WEB_URL } from './ports'

const PAGES = [
  { path: '/precons', asked: /\/api\/precons$/, loaded: 'main [data-slot="play-deck"]' },
  { path: '/decks', asked: /\/api\/decks$/, loaded: 'main [data-deck]' },
  { path: '/games', asked: /\/api\/me\/games/, loaded: 'main [data-game]' },
] as const

for (const { path, asked, loaded } of PAGES)
  for (const [width, height] of [
    [1400, 900],
    [390, 844],
    [844, 390],
  ] as const)
    test(`Retry on ${path} keeps the keyboard at its place at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await answerFrom(page, account())
      let broken = true
      await page.route(asked, (route) =>
        broken ? route.fulfill({ status: 500, json: { error: 'no' } }) : route.fallback(),
      )
      await page.goto(`${DEV_WEB_URL}${path}`)
      const retry = page.locator('main').getByRole('button', { name: 'Retry' })
      await retry.focus()
      broken = false
      await page.keyboard.press('Enter')
      await expect(page.locator(loaded).first()).toBeVisible()
      await expect
        .poll(() => page.evaluate(() => document.querySelector('main')?.contains(document.activeElement)))
        .toBe(true)
      await page.keyboard.press('Tab')
      expect(await page.evaluate(() => document.activeElement?.closest('main') !== null)).toBe(true)
    })
