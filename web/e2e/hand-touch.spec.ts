// Goal: in a hand on a touch screen a finger that chose one card reaches the next: with any card chosen, the strip that shows of every other card takes the press meant for it, for hands of 7 to 14 cards, upright and on its side, in a discard and at priority.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

test.use({ hasTouch: true, isMobile: true })

/** The cards of the hand whose showing strip gives a press at its middle to another card; `chosen` is skipped. */
const wrongPresses = (page: Page, chosen: string) =>
  page.evaluate((id) => {
    const line = document.querySelector('[data-region="hand"] ul[aria-label$="\'s hand"]')
    if (line === null) throw new Error('no hand')
    const seen = line.getBoundingClientRect()
    const slots = [...line.querySelectorAll<HTMLElement>('[data-slot="hand-slot"]')]
    const idOf = (element: Element | null | undefined) =>
      element?.querySelector('button[data-object-id]')?.getAttribute('data-object-id')
    return slots.flatMap((slot, index) => {
      if (idOf(slot) === id) return []
      const box = slot.getBoundingClientRect()
      const next = slots[index + 1]?.getBoundingClientRect()
      const right =
        next !== undefined && next.left > box.left && next.left < box.right ? next.left : box.right
      const x = (box.left + right) / 2
      if (x < seen.left + 2 || x > seen.right - 2) return []
      const wrong = [0.3, 0.6].filter((part) => {
        const hit = document.elementFromPoint(x, box.top + box.height * part)
        return idOf(hit?.closest('[data-slot="hand-slot"]')) !== idOf(slot)
      })
      return wrong.map((part) => `${idOf(slot)} at ${part}`)
    })
  }, chosen)

for (const [width, height] of [
  [390, 844],
  [844, 390],
] as const) {
  for (const cards of [7, 9, 14]) {
    for (const prompt of ['discard', 'priority'] as const) {
      test(`${cards} cards at ${width}x${height}, ${prompt}`, async ({ page }) => {
        await page.setViewportSize({ width, height })
        await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=${prompt}&hand=${cards}`)
        const buttons = page.locator('[data-region="hand"] ul[aria-label$="\'s hand"] button[data-object-id]')
        await expect(buttons).toHaveCount(cards)
        for (const at of [0, 1, 3, cards - 2]) {
          const button = buttons.nth(at)
          await button.evaluate((element) => {
            element.scrollIntoView({ inline: 'center', block: 'nearest' })
            element.focus()
          })
          await page.waitForTimeout(400)
          const id = (await button.getAttribute('data-object-id')) ?? ''
          expect(await wrongPresses(page, id), `card ${at} chosen`).toEqual([])
        }
      })
    }
  }
}
