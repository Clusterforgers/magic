// Goal: the deck builder is no wider than a touch phone, whose buttons are 44 px: at 390 and 360 px every view of the deck (pictures, list, stats, played by hand) and the search leave the page still sideways, and a tile's controls stay inside its tile, and at a desktop zoomed to 200 % the cards scroll with the page while Save stays in sight, on the dev route (no server).
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

test.use({ hasTouch: true, isMobile: true })

/** What reaches past the window's right edge, and tile controls past their tile. */
const outside = (page: Page): Promise<string[]> =>
  page.evaluate(() => {
    const out: string[] = []
    const { scrollWidth } = document.documentElement
    if (scrollWidth > screen.width) out.push(`the page is ${scrollWidth} px wide`)
    for (const button of document.querySelectorAll('li[data-line] button')) {
      const tile = button.closest('li')?.getBoundingClientRect()
      const box = button.getBoundingClientRect()
      if (tile !== undefined && box.right > tile.right + 1)
        out.push(
          `${button.getAttribute('aria-label') ?? button.textContent}: ${box.right} past ${tile.right}`,
        )
    }
    return out
  })

for (const width of [390, 360]) {
  for (const deck of ['mixed', 'partners']) {
    test(`the deck ${deck} fits ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 844 })
      await page.goto(`${DEV_WEB_URL}/dev/builder?deck=${deck}`)
      const show = page.getByRole('group', { name: 'Show', exact: true })
      await show.getByRole('button', { name: /^Deck/ }).click()
      const look = page.getByRole('group', { name: 'Show cards as' })
      for (const as of ['Pictures', 'List']) {
        await look.getByRole('button', { name: as }).click()
        await expect(page.locator('li[data-line]').first()).toBeVisible()
        expect(await outside(page), as).toEqual([])
      }
      for (const tab of [/^Stats/, /^Played by hand/]) {
        await page.getByRole('tab', { name: tab }).click()
        expect(await outside(page), String(tab)).toEqual([])
      }
      await show.getByRole('button', { name: 'Search' }).click()
      expect(await outside(page), 'Search').toEqual([])
    })
  }
}

test.describe('zoomed to 200 %', () => {
  test.use({ hasTouch: false, isMobile: false })

  for (const [width, height] of [
    [700, 450],
    [640, 360],
  ] as const) {
    test(`the cards scroll with the page at ${width} by ${height}, never in a slit of their own`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/builder?deck=mixed`)
      const last = page.locator('li[data-line]').last()
      await last.scrollIntoViewIfNeeded()
      const slits = await page.evaluate(() =>
        [...document.querySelectorAll('main *')]
          .filter(
            (one) =>
              /auto|scroll/.test(getComputedStyle(one).overflowY) && one.scrollHeight > one.clientHeight + 1,
          )
          .map((one) => `${one.clientHeight} px of ${one.scrollHeight}`),
      )
      expect(slits).toEqual([])
      expect(await page.evaluate(() => scrollY)).toBeGreaterThan(height)
      await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeInViewport()
    })
  }
})
