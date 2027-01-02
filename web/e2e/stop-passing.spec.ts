// Goal: a yield can be ended whatever the table asks: "Stop passing" stands whole over the longest questions of a phone on its side and of a low window, and the answers under it stay in the window.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const SIZES = [
  { width: 844, height: 390, hasTouch: true },
  { width: 1280, height: 720, hasTouch: false },
]
/** Questions of one to five lines, with and without steps, shares and a clock. */
const ASKED = ['ask-may', 'targets-shares', 'ask-chain', 'asked-draw', 'asked-number', 'ask-charm', 'pay']

for (const { width, height, hasTouch } of SIZES)
  test.describe(`at ${width}x${height}`, () => {
    test.use({ viewport: { width, height }, hasTouch })
    for (const prompt of ASKED)
      test(`"Stop passing" is whole over ${prompt}`, async ({ page }) => {
        await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&passing=1&prompt=${prompt}`)
        const stop = page.getByRole('button', { name: 'Stop passing' })
        await expect(stop).toBeVisible()
        await page.evaluate(() => document.fonts.ready.then(() => undefined))
        await expect(stop).toBeInViewport({ ratio: 0.99 })
        for (const answer of await page
          .locator('[data-region="controls"] [data-slot="prompt-actions"] button')
          .all())
          await expect(answer).toBeInViewport({ ratio: 0.99 })
      })
  })
