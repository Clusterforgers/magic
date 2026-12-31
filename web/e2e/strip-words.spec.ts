// Goal: no word at the table is a scrap: what the top of the stack aims at shows a start one can read or gives way whole, at every width of the strip, and the band that asks to pick a card for a command takes the width of its words on a phone, in light and dark, and names no key to a finger.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const TABLES = {
  'four seats': 'seats=4&prompt=priority&turn=you&fx=activate',
  'six seats': 'seats=6&prompt=priority&turn=you&fx=activate',
  'a boss fight': 'boss=1&prompt=priority&turn=you&fx=activate',
} as const

for (const [name, query] of Object.entries(TABLES))
  for (const theme of ['light', 'dark'] as const)
    test(`the top of the stack aims in whole words or none, ${name}, ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme })
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
      const aims = page.locator('[data-slot="chip-targets"]').first()
      // The scene opens, then an ability is activated.
      await expect(aims).toBeAttached({ timeout: 20_000 })
      for (const width of [1400, 1180, 1024, 900, 844, 780, 740, 700, 660, 620])
        for (const words of ['→ Serra Angel', '→ Svyelun of Sea and Sky, Bo']) {
          await page.setViewportSize({ width, height: width > 900 ? 800 : 390 })
          await page.waitForTimeout(150)
          const seen = await aims.evaluate((one, text) => {
            const inner = one.lastElementChild ?? one
            const before = inner.textContent
            inner.textContent = text
            const box = one.getBoundingClientRect()
            const line = inner.getBoundingClientRect()
            const drawn = line.top < box.bottom - 2 ? Math.min(line.right, box.right) - line.left : 0
            inner.textContent = before
            return Math.round(drawn)
          }, words)
          if (seen > 0) expect(seen, `"${words}" at ${width} px`).toBeGreaterThanOrEqual(47)
        }
    })

for (const theme of ['light', 'dark'] as const)
  test(`the band that asks for a card stands on one line of a phone, ${theme}`, async ({ browser }) => {
    const context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      isMobile: true,
      colorScheme: theme,
    })
    const page = await context.newPage()
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=priority&turn=you`)
    await page.getByRole('button', { name: /^Commands, log, chat and stack/ }).click()
    await page.getByRole('tab', { name: /^Commands/ }).click()
    await page.locator('[data-command="pick"]').click()
    const band = page.locator('[data-slot="pick-banner"]')
    await expect(band).toBeInViewport({ ratio: 1 })
    expect((await band.boundingBox())?.height ?? 999).toBeLessThanOrEqual(56)
    await expect(band.getByText('Escape cancels.')).toBeHidden()
    await context.close()
  })

for (const [width, height] of [
  [844, 390],
  [390, 844],
] as const)
  test(`the reason that nothing can be played stands whole on its line at ${width}x${height}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=priority&turn=you`)
    const line = page
      .locator('[data-region="controls"] .prompt-sentence-clamp, .decision-home .prompt-sentence-clamp')
      .first()
    await expect(line).toBeVisible()
    for (const words of ['No play: too little mana.', 'No play: land played, too little mana.']) {
      const cut = await line.evaluate((one, text) => {
        one.textContent = text
        return one.scrollHeight - one.clientHeight
      }, words)
      expect(cut, words).toBeLessThanOrEqual(1)
    }
  })
