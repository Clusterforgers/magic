// Goal: a pinned card preview fits and reads at 1400x900, 1920x1080 and a 390x844 phone, in a duel, four seats, Two-Headed Giant and the boss fight: its panel is whole inside the window, the picture is as wide as the hovered preview's, the text stands beside the picture on a wide window (a panel as tall as the picture that does not change size from card to card) and in a sheet over the hand on a phone, the card it shows is not under it, no line of its text is said twice, the middle of a small face is clear of its By-hand mark, and Close and Escape close it.
import { expect, test } from './test'
import type { Locator, Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

const MODES = [
  ['a duel', 'seats=2&states=1'],
  ['four seats', 'seats=4&states=1'],
  ['Two-Headed Giant', 'seats=4&teams=2hg&states=1'],
  ['the boss fight', 'seats=4&boss=1'],
] as const

const SIZES = [
  [1400, 900],
  [1920, 1080],
  [390, 844],
] as const

interface Rect {
  x: number
  y: number
  width: number
  height: number
}

const meets = (a: Rect, b: Rect): boolean =>
  a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y

async function open(page: Page, query: string, width: number, height: number): Promise<void> {
  await page.setViewportSize({ width, height })
  await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
  await page.waitForFunction(() => document.querySelectorAll('[data-battlefield-seat]').length > 0)
  await page.waitForTimeout(600)
}

async function boxOf(locator: Locator): Promise<Rect> {
  const box = await locator.boundingBox()
  if (box === null) throw new Error('not drawn')
  return box
}

/** The cards of the viewer's board that are drawn: the first, one in the middle and the last. */
async function someCards(page: Page): Promise<Locator[]> {
  const cards = page.locator('[data-battlefield-seat="0"] button[data-object-id]:visible')
  const count = await cards.count()
  expect(count).toBeGreaterThan(2)
  return [cards.first(), cards.nth(Math.floor(count / 2)), cards.nth(count - 1)]
}

/**
 * A point of `card`, relative to it, off its marks (its middle where every point is one): a press on a mark is the
 * mark's (the By-hand chip opens its clause list), and on a text face above the smallest the chip can stand in the
 * middle.
 */
async function faceSpot(card: Locator): Promise<{ x: number; y: number }> {
  return card.evaluate((element) => {
    const rect = element.getBoundingClientRect()
    for (const fy of [0.5, 0.15, 0.85, 0.3, 0.7]) {
      for (const fx of [0.5, 0.25, 0.75]) {
        const x = rect.width * fx
        const y = rect.height * fy
        const hit = document.elementFromPoint(rect.left + x, rect.top + y)
        if (hit?.closest('[data-slot="card-support"]') !== null) continue
        return { x, y }
      }
    }
    return { x: rect.width / 2, y: rect.height / 2 }
  })
}

/** The small faces (70 px and under) of marked cards whose middle is on the By-hand mark: none, the mark is in a corner. */
async function coveredMiddles(page: Page): Promise<number> {
  return page.evaluate(() => {
    let covered = 0
    for (const card of document.querySelectorAll<HTMLElement>('button[data-object-id]')) {
      const rect = card.getBoundingClientRect()
      if (rect.width === 0 || rect.width > 70 || card.querySelector('[data-slot="card-support"]') === null)
        continue
      const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2)
      if (card.contains(hit) && hit?.closest('[data-slot="card-support"]') != null) covered += 1
    }
    return covered
  })
}

for (const [mode, query] of MODES) {
  for (const [width, height] of SIZES) {
    test(`${mode} at ${width}x${height}: the pinned preview fits, keeps its picture and says nothing twice`, async ({
      page,
    }) => {
      await open(page, query, width, height)
      const panel = page.getByTestId('card-preview')
      const phone = width < 640
      // A press on the middle of a small card is the card's: its By-hand mark stands in a corner.
      expect(await coveredMiddles(page)).toBe(0)
      const sizes: Rect[] = []
      for (const card of await someCards(page)) {
        await card.scrollIntoViewIfNeeded()
        const position = await faceSpot(card)
        let hovered: string | null = null
        if (!phone) {
          await card.hover({ force: true, position })
          await expect(panel).toBeVisible()
          hovered = await panel.getAttribute('data-picture')
        }
        await card.click({ force: true, position })
        await expect(panel).toHaveAttribute('data-pinned', 'true')
        await expect(panel).toHaveAttribute('data-layout', phone ? 'sheet' : 'wide')
        // The picture is the hovered one's: the text never costs it a pixel.
        if (hovered !== null) await expect(panel).toHaveAttribute('data-picture', hovered)
        const picture = await boxOf(panel.locator('[data-slot="preview-card"]'))
        expect(Math.round(picture.width)).toBe(Number(await panel.getAttribute('data-picture')))
        // Whole inside the window, and the window does not scroll.
        const box = await boxOf(panel)
        expect(box.x).toBeGreaterThanOrEqual(0)
        expect(box.y).toBeGreaterThanOrEqual(0)
        expect(box.x + box.width).toBeLessThanOrEqual(width)
        expect(box.y + box.height).toBeLessThanOrEqual(height)
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
        sizes.push(box)
        // The head with the name and Close is in view, and the text is beside the picture or under it.
        const head = await boxOf(panel.locator('[data-slot="preview-head"]'))
        expect(meets(head, box)).toBe(true)
        const details = await boxOf(panel.locator('[data-slot="preview-details"]'))
        if (phone) expect(details.y).toBeGreaterThanOrEqual(picture.y + picture.height - 1)
        else expect(details.x).toBeGreaterThanOrEqual(picture.x + picture.width - 1)
        // No line of the text is there twice.
        const lines = await panel
          .locator('[data-slot="preview-details"] li, [data-slot="preview-details"] dd')
          .allInnerTexts()
        const said = lines.map((line) => line.trim().toLowerCase()).filter((line) => line !== '')
        expect(new Set(said).size, said.join(' | ')).toBe(said.length)
        // On a wide window the board narrows beside the panel, so its card is not under it.
        if (!phone) {
          await expect
            .poll(async () => meets(await boxOf(panel), await boxOf(card)), {
              message: 'the card is under its panel',
            })
            .toBe(false)
        }
        await panel.getByRole('button', { name: 'Close preview' }).click()
        await expect(page.locator('[data-testid="card-preview"][data-pinned]')).toHaveCount(0)
        // The pointer may now rest on a card the panel covered, which shows that card: off the table nothing is shown.
        await page.mouse.move(2, 2)
        await expect(panel).toHaveCount(0)
      }
      // A wide panel is one size whatever the card says.
      if (!phone) {
        expect(
          new Set(sizes.map((size) => `${Math.round(size.width)}x${Math.round(size.height)}`)).size,
        ).toBe(1)
      }
      // Escape closes a pinned preview too.
      const [first] = await someCards(page)
      if (first !== undefined) await first.click({ force: true, position: await faceSpot(first) })
      await expect(panel).toBeVisible()
      await page.keyboard.press('Escape')
      await expect(panel).toHaveCount(0)
    })
  }
}
