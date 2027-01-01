// Goal: a mark stands on the card it belongs to: at every size the count of a pile hangs on the foot of its front card, lying or upright, and a hand card held by a finger or the mouse draws no ground wider than itself.
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { withPictures } from './paintMarks'
import { DEV_WEB_URL } from './ports'

const SIZES = [
  { width: 1400, height: 900 },
  { width: 820, height: 1180 },
  { width: 390, height: 844 },
  { width: 844, height: 390 },
]
const SCENES = ['crowd=1&prompt=priority', 'seats=4&pod=worst', 'seats=2&prompt=priority&turn=you']

/** For every counted pile: whether it lies tapped, and how far the count's foot is from the foot of the face, in px. */
const counts = (page: Page): Promise<Array<{ tapped: boolean; off: number }>> =>
  page.locator('button[data-stack]:has([data-slot="stack-count"])').evaluateAll((piles) =>
    piles.map((pile) => {
      const foot = (part: Element | null | undefined) => part?.getBoundingClientRect().bottom ?? NaN
      return {
        tapped: pile.hasAttribute('data-tapped'),
        off: Math.round(foot(pile.querySelector('[data-slot="stack-count"]')) - foot(pile.firstElementChild)),
      }
    }),
  )

for (const faces of ['on', 'text'])
  test(`the count of a pile hangs on the foot of its front card, pictures ${faces}`, async ({ page }) => {
    await page.addInitScript((choice) => localStorage.setItem('mtg.cardImages', choice), faces)
    if (faces === 'on') await withPictures(page)
    const seen = { tapped: 0, upright: 0 }
    for (const size of SIZES) {
      await page.setViewportSize(size)
      for (const scene of SCENES) {
        await page.goto(`${DEV_WEB_URL}/dev/table?${scene}${faces === 'on' ? '&cards=real' : ''}`)
        await expect(page.locator('[data-region="hand"] button[data-object-id]').first()).toBeVisible()
        if (faces === 'on') await expect(page.locator('[data-slot="card-picture"]').first()).toBeAttached()
        await page.evaluate(() => document.fonts.ready.then(() => undefined))
        const all = await counts(page)
        for (const pile of all) {
          seen[pile.tapped ? 'tapped' : 'upright'] += 1
          expect(
            Math.abs(pile.off),
            `${size.width}x${size.height} ${scene} ${JSON.stringify(pile)}`,
          ).toBeLessThan(9)
        }
      }
    }
    expect(seen.tapped).toBeGreaterThan(0)
    expect(seen.upright).toBeGreaterThan(0)
  })

for (const size of SIZES)
  test(`a lifted hand card is no wider than a card at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=priority&turn=you&hand=9`)
    const card = page
      .locator('[data-region="hand"] ul[aria-label$="\'s hand"] button[data-object-id]')
      .first()
    await expect(card).toBeVisible()
    const box = await card.boundingBox()
    if (box === null) throw new Error('the first card has no box')
    await page.mouse.move(box.x + box.width / 2, box.y + 14)
    await page.mouse.down()
    await page.mouse.move(box.x + box.width / 2 + 12, box.y + 14, { steps: 4 })
    const lifted = page.locator('[data-slot="hand-drag-face"]')
    await expect(lifted).toHaveCount(1)
    const drawn = await lifted.evaluate((face) => (face as HTMLElement).offsetWidth)
    await page.mouse.up()
    expect(drawn).toBeLessThanOrEqual(Math.ceil(box.width) + 2)
  })
