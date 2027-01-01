// Goal: on a phone turned sideways the words of a timed decision's clock stand on one line of their own under the asking card, whatever is asked, with every answer in the window.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

test.use({ baseURL: DEV_WEB_URL, viewport: { width: 844, height: 390 } })

for (const prompt of ['yesno-clock', 'targets-clock', 'cards-clock', 'order-clock'])
  test(`the clock of ${prompt} reads on one line`, async ({ page }) => {
    await page.goto(`/dev/table?seats=4&prompt=${prompt}`)
    const timer = page.locator('.decision-home [data-slot="response-clock"] [role="timer"]')
    await timer.waitFor()
    await expect
      .poll(() =>
        timer.evaluate((words) => {
          const range = document.createRange()
          range.selectNodeContents(words)
          const home = words.closest('.decision-home')
          const answers = [...(home?.querySelectorAll('[data-slot="prompt-actions"] button') ?? [])]
          return {
            lines: new Set([...range.getClientRects()].map((line) => Math.round(line.top))).size,
            out: answers.filter((answer) => answer.getBoundingClientRect().bottom > innerHeight).length,
          }
        }),
      )
      .toEqual({ lines: 1, out: 0 })
  })
