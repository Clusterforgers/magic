// Goal: the picker of a hero's deck shows decks at every size: a group of decks stands whole between the search and the buttons without scrolling, the large preview only beside them, and nothing shows below the buttons, which stand on the dialog's edge.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

test.use({ baseURL: DEV_WEB_URL })

for (const [width, height] of [
  [1400, 900],
  [1280, 720],
  [844, 390],
  [390, 844],
] as const) {
  test(`shows decks first at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.goto('/dev/delve?state=lobby')
    await page.getByRole('button', { name: 'Change deck for Ana' }).click()
    const dialog = page.getByRole('dialog', { name: 'Choose a deck for Ana' })
    await expect(dialog.locator('[data-deck]').first()).toBeAttached()
    await expect
      .poll(() =>
        dialog.evaluate((box) => {
          const at = (selector: string) => box.querySelector(selector)?.getBoundingClientRect()
          const answers = at('[data-slot="picker-answers"]')
          const group = at('[data-group] h3')
          const preview = at('[data-slot="deck-preview"]')
          if (answers === undefined || group === undefined) return 'not drawn'
          const edge = box.getBoundingClientRect().bottom
          return {
            decks: group.bottom <= answers.top,
            edge: Math.abs(edge - answers.bottom) <= 2,
            beside: preview === undefined || preview.height === 0 || preview.left > group.right,
          }
        }),
      )
      .toEqual({ decks: true, edge: true, beside: true })
  })
}
