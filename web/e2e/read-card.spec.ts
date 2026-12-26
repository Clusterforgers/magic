// Goal: a mouse and a finger read a card that a press would play or choose: held, right clicked or with R it opens, the question waits as it was, and the press that closes it does nothing else. The keyboard alone reads a card of the opening hand and a row of the triggers to order, and gets its place back.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

const HAND = '[data-slot="hand-slot"]:not([data-commander]) button[data-highlight="legal"]'
/** What asks, the card a press on it would play or choose, and whether the board shows the choice. */
const PLACES = [
  ['a playable card in hand', 'seats=2&prompt=priority', HAND],
  ['a legal target', 'seats=2&prompt=targets', '[data-area="opponents"] button[data-highlight="legal"]'],
  ['a card of a search', 'seats=2&prompt=cards-many', '[data-candidate]'],
  ['a target with four seats', 'seats=4&prompt=targets', 'button[data-object-id][data-highlight="legal"]'],
] as const

const HELD_MS = 700

async function open(page: Page, query: string) {
  await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
  await page.waitForFunction(() => document.querySelectorAll('[data-battlefield-seat]').length > 0)
  await page.waitForTimeout(600)
}

/** What the player has chosen and what still asks. */
const question = (page: Page) =>
  page.evaluate(() => ({
    asks: document.querySelector('[data-decision]')?.getAttribute('data-decision') ?? null,
    chosen: document.querySelectorAll('[data-highlight="selected"], [data-candidate][aria-pressed="true"]')
      .length,
    hand: document.querySelectorAll('[data-slot="hand-slot"]').length,
  }))

for (const [width, height] of [
  [1400, 900],
  [1280, 720],
] as const) {
  for (const [what, query, selector] of PLACES) {
    test(`the mouse reads ${what} at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await open(page, query)
      await expect(page.locator('[data-decision]').first()).toBeAttached()
      await expect(page.locator(selector).nth(1)).toBeVisible()
      const before = await question(page)
      const box = await page.locator(selector).nth(1).boundingBox()
      if (box === null) throw new Error('not drawn')
      const [x, y] = [box.x + box.width / 2, box.y + box.height * 0.3]
      const pinned = page.locator('[data-testid="card-preview"][data-pinned]')
      const ways = {
        hold: async () => {
          await page.mouse.down()
          await page.waitForTimeout(HELD_MS)
          await page.mouse.up()
        },
        right: () => page.mouse.click(x, y, { button: 'right' }),
        key: () => page.keyboard.press('r'),
      }
      for (const [name, read] of Object.entries(ways)) {
        await page.mouse.move(x + 6, y + 6)
        await page.mouse.move(x, y)
        await expect(page.getByTestId('card-preview')).toBeVisible()
        await read()
        await expect(pinned, name).toBeVisible()
        expect(await question(page), `${name} opens`).toEqual(before)
        // The press lands on the card itself, which it would play or choose, or on the top bar where the panel or the
        // menu lies over the card.
        const over = await page.evaluate(
          ([at, down]) =>
            document
              .elementFromPoint(at, down)
              ?.closest('[data-testid="card-preview"], [data-slot="manual-menu"]') != null,
          [x, y] as const,
        )
        if (over) await page.mouse.click(width / 2, 4)
        else await page.mouse.click(x, y)
        await expect(pinned, name).toHaveCount(0)
        expect(await question(page), `${name} closes`).toEqual(before)
        await page.mouse.move(2, 2)
        await page.waitForTimeout(900)
      }
    })
  }
}

/** What asks, and where the keyboard stands to read: an arrow lands on the hand, Tab on the rows. */
const BY_KEY = [
  ['a card of the opening hand', 'seats=2&prompt=mulligan&hand=7', 'ArrowRight', '[data-opening-card]'],
  ['a row of the triggers to order', 'seats=2&prompt=order', 'Tab', '[data-slot="trigger-row"] [data-move]'],
] as const

for (const [width, height] of [
  [1400, 900],
  [1280, 720],
] as const) {
  for (const [what, query, key, place] of BY_KEY) {
    test(`R reads ${what} without a mouse at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await open(page, query)
      const stands = () => page.evaluate((at) => document.activeElement?.matches(at) === true, place)
      for (let tries = 0; tries < 60 && !(await stands()); tries += 1) await page.keyboard.press(key)
      expect(await stands()).toBe(true)
      const before = await question(page)
      const pinned = page.locator('[data-testid="card-preview"][data-pinned]')
      await page.keyboard.press('r')
      await expect(pinned).toBeVisible()
      await page.keyboard.press('r')
      await expect(pinned).toHaveCount(0)
      expect(await stands()).toBe(true)
      expect(await question(page)).toEqual(before)
    })
  }
}
