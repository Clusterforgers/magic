// Goal: on the development table at a desktop, a tablet and a phone size, with two and four seats, the help menu runs the table tour through every step with its card inside the window and, at every step but the first, one anchor lit with the coach's ring on it, and opens the rules lexicon, whose search finds a rules term; at a desktop and a phone the page tours of the lexicon and of Create a game light each anchor with the ring, the pointer over no text and, off a phone, between the ring and the card, keep the card inside the window and lead on to the next page.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

const SIZES = [
  { width: 1400, height: 900 },
  { width: 1024, height: 768 },
  { width: 390, height: 844 },
]

/** The lit anchor's element and the ring's own place (not its box: it pulses as it arrives). */
async function lit(page: Page, slot = 'table-tour') {
  return page.evaluate((slot) => {
    const root = document.querySelector<HTMLElement>(`[data-slot="${slot}"]`)
    const target = root?.dataset['coachLit'] ?? ''
    const zone = /^(hand|board|command|opp|stack):/.exec(target)?.[1]
    const element =
      target === ''
        ? null
        : zone === undefined
          ? document.querySelector(`[data-coach="${target}"]`)
          : document.querySelector(`[data-coach-zone="${zone}"] [data-object-id]`)
    const rect = element?.getBoundingClientRect()
    const rings = [...document.querySelectorAll<HTMLElement>('[data-slot="coach-ring"]')]
    const ring = rings[0]
    return {
      target,
      rings: rings.length,
      element:
        rect === undefined ? null : { x: rect.left, y: rect.top, width: rect.width, height: rect.height },
      ring:
        ring === undefined
          ? null
          : {
              x: parseFloat(ring.style.left),
              y: parseFloat(ring.style.top),
              width: parseFloat(ring.style.width),
            },
    }
  }, slot)
}

/** Waits until the coach's ring lies on the lit anchor of the tour in `slot`, on the coach's beat. */
async function ringOn(page: Page, slot: string): Promise<void> {
  await expect
    .poll(async () => {
      const now = await lit(page, slot)
      if (now.target === '' || now.rings !== 1 || now.element === null || now.ring === null) return 'unlit'
      const off = Math.abs(now.ring.x + 4 - now.element.x) + Math.abs(now.ring.width - 8 - now.element.width)
      return off < 2 ? 'on' : `off by ${off}`
    })
    .toBe('on')
}

/** Expects the tour card wholly inside the window. */
async function inside(page: Page, size: { width: number; height: number }): Promise<void> {
  const box = await page.locator('[data-slot="tour-card"]').boundingBox()
  expect(box).not.toBeNull()
  if (box === null) return
  expect(box.x).toBeGreaterThanOrEqual(0)
  expect(box.y).toBeGreaterThanOrEqual(0)
  expect(box.x + box.width).toBeLessThanOrEqual(size.width)
  expect(box.y + box.height).toBeLessThanOrEqual(size.height)
}

async function openHelp(page: Page, item: string): Promise<void> {
  // The dev route's Effects button lies over the top bar on a phone; the keyboard reaches Help all the same.
  await page.getByRole('button', { name: 'Help' }).focus()
  await page.keyboard.press('Enter')
  await page.getByRole('menuitem', { name: item }).click()
}

for (const seats of [2, 4])
  for (const size of SIZES) {
    test(`the tour and the lexicon at ${seats} seats, ${size.width}x${size.height}`, async ({ page }) => {
      await page.setViewportSize(size)
      await page.goto(`${DEV_WEB_URL}/dev/table?seats=${seats}&turn=you&prompt=priority`)
      await expect(page.locator('[data-region="hand"]')).toBeVisible()

      await openHelp(page, 'Table tour')
      const root = page.locator('[data-slot="table-tour"]')
      const card = page.locator('[data-slot="tour-card"]')
      await expect(root).toHaveAttribute('data-tour-index', '0')
      const total = Number(await root.getAttribute('data-tour-count'))
      expect(total).toBeGreaterThan(5)
      for (let step = 0; step < total; step += 1) {
        await expect(root).toHaveAttribute('data-tour-index', String(step))
        await expect(card).toBeVisible()
        if (step > 0) await ringOn(page, 'table-tour')
        await inside(page, size)
        await card.getByRole('button', { name: step === total - 1 ? 'Done' : 'Next' }).click()
      }
      await expect(root).toHaveCount(0)

      await openHelp(page, 'Rules lexicon')
      const lexicon = page.getByRole('dialog', { name: 'Rules lexicon' })
      await lexicon.getByRole('searchbox', { name: 'Search the lexicon' }).fill('upkeep')
      await expect(lexicon.locator('[data-slot="lexicon-entry"]').first()).toContainText('Upkeep')
      await page.keyboard.press('Escape')
      await expect(lexicon).toHaveCount(0)
    })
  }

/**
 * The coach's pointer at rest covers neither the lit box nor any text of the page; where `facing` it stands between its
 * ring and the tour card, on the side that faces the card.
 */
async function pointerClear(page: Page, label: string, facing: boolean): Promise<void> {
  // The card slides to its place in 220 ms.
  await page.waitForTimeout(300)
  const seen = await page.evaluate(() => {
    const pointer = document.querySelector<HTMLElement>('[data-slot="coach-pointer"]')
    const ring = document.querySelector('[data-slot="coach-ring"]')?.getBoundingClientRect()
    const card = document.querySelector('[data-slot="tour-card"]')?.getBoundingClientRect()
    if (pointer === null || ring === undefined || card === undefined) return null
    const side = pointer.getAttribute('data-side')
    const upright = side === 'above' || side === 'below'
    const [x, y] = [Number.parseFloat(pointer.style.left) + 8, Number.parseFloat(pointer.style.top) + 5]
    const [w, h] = upright ? [16, 10] : [10, 16]
    const box = { left: x - w / 2, right: x + w / 2, top: y - h / 2, bottom: y + h / 2 }
    const meets = (a: typeof box, b: DOMRect): boolean =>
      a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
    const faces =
      side === 'below'
        ? card.top >= ring.bottom
        : side === 'above'
          ? card.bottom <= ring.top
          : side === 'right'
            ? card.left >= ring.right
            : card.right <= ring.left
    const texts: string[] = []
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      if ((node.textContent ?? '').trim() === '') continue
      if (node.parentElement?.closest('[data-coach-layer], [aria-hidden="true"]')) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      // Text under the pointer counts where it shows: the topmost element there, past the coach's layer, holds it.
      const shows = (rect: DOMRect): boolean => {
        const x = (Math.max(rect.left, box.left) + Math.min(rect.right, box.right)) / 2
        const y = (Math.max(rect.top, box.top) + Math.min(rect.bottom, box.bottom)) / 2
        const top = document
          .elementsFromPoint(x, y)
          .find((each) => each.closest('[data-coach-layer]') === null)
        return top !== undefined && top.contains(node)
      }
      if ([...range.getClientRects()].some((rect) => rect.width > 0 && meets(box, rect) && shows(rect)))
        texts.push((node.textContent ?? '').trim().slice(0, 30))
    }
    return { faces, onRing: meets(box, ring), texts }
  })
  expect(seen, label).not.toBeNull()
  if (facing) expect(seen?.faces, `${label}: the pointer faces the card`).toBe(true)
  expect(seen?.onRing, `${label}: the pointer covers the lit box`).toBe(false)
  expect(seen?.texts, `${label}: text under the pointer`).toEqual([])
}

/** Starts the Learn page's tutorial called `title`. */
async function startTutorial(page: Page, title: string): Promise<void> {
  await page.goto('/learn')
  await page
    .getByRole('list', { name: 'Tutorials' })
    .getByRole('listitem')
    .filter({ hasText: title })
    .getByRole('button', { name: /Start|Replay/ })
    .click()
}

for (const size of [SIZES[0], SIZES[2]].filter((each) => each !== undefined)) {
  test(`the lexicon's page tour lights each part at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size)
    await startTutorial(page, 'The rules lexicon')
    const root = page.locator('[data-slot="page-tour"]')
    await expect(root).toHaveAttribute('data-tour-count', '4')
    for (let step = 0; step < 4; step += 1) {
      await expect(root).toHaveAttribute('data-tour-index', String(step))
      if (step < 3) await ringOn(page, 'page-tour')
      // A phone's bar lies far from the lit part: there the pointer may take another side to keep off the text.
      if (step < 3) await pointerClear(page, `step ${step} at ${size.width}x${size.height}`, size.width > 600)
      await inside(page, size)
      await page
        .locator('[data-slot="tour-card"]')
        .getByRole('button', { name: step === 3 ? 'Done' : 'Next' })
        .click()
    }
    await expect(root).toHaveCount(0)
    await expect(page.getByRole('dialog', { name: 'Rules lexicon' })).toHaveCount(0)
  })

  test(`the lobby's page tour walks Create a game and leads on at ${size.width}x${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size)
    await startTutorial(page, 'Choosing a deck and seats')
    await expect(page).toHaveURL(/\/new$/)
    const root = page.locator('[data-slot="page-tour"]')
    const card = page.locator('[data-slot="tour-card"]')
    for (const [step, target] of ['create.game', 'create.options', 'create.footer'].entries()) {
      await expect(root).toHaveAttribute('data-tour-index', String(step))
      await ringOn(page, 'page-tour')
      await expect(root).toHaveAttribute('data-coach-lit', target)
      await inside(page, size)
      await card.getByRole('button', { name: 'Next' }).click()
    }
    // The next part runs in the lobby: until it shows, the card says how to get there and waits.
    await expect(card.getByRole('heading', { name: 'Continue the tour' })).toBeVisible()
    await expect(card.locator('[data-slot="tour-waiting"]')).toBeVisible()
    await inside(page, size)
    // The page under the tour stays usable.
    await expect(page.locator('[data-coach="create.footer"] button[type="submit"]')).toBeEnabled()
    await card.getByRole('button', { name: 'End tour' }).click()
    await expect(root).toHaveCount(0)
  })
}
