// Goal: on a phone held upright nothing of the decision bar's first line lies over another: the clock of a question is one line beside the asking card or over an attack or a block, clear of the combat total, and the notice that somebody sees the hand gives way to the question; a phone on its side shows the cards of a target question under the players, and keeps the words of Undo and of the watchers' notice whole; the button that advises a teammate stands whole in both.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

test.use({ baseURL: DEV_WEB_URL, viewport: { width: 390, height: 844 } })

/** The pairs of `parts` in the page whose boxes share more than a hair. */
const overlaps = (page: Page, parts: readonly string[]): Promise<string[]> =>
  page.evaluate((names) => {
    const drawn = names.flatMap((name) =>
      [...document.querySelectorAll(`[data-region="controls"] ${name}`)].flatMap((part) => {
        const box = part.getBoundingClientRect()
        return box.width > 2 && box.height > 2 ? [{ name, box }] : []
      }),
    )
    return drawn.flatMap((one, at) =>
      drawn
        .slice(at + 1)
        .filter(
          ({ box }) =>
            Math.min(box.right, one.box.right) - Math.max(box.left, one.box.left) > 1 &&
            Math.min(box.bottom, one.box.bottom) - Math.max(box.top, one.box.top) > 1,
        )
        .map((other) => `${one.name} and ${other.name}`),
    )
  }, parts)

for (const prompt of ['yesno-clock', 'targets-clock', 'cards-clock', 'option-clock', 'block-clock'])
  test(`the clock of ${prompt} is one clear line`, async ({ page }) => {
    await page.goto(`/dev/table?seats=4&prompt=${prompt}`)
    const timer = page.locator('[data-region="controls"] [role="timer"]')
    await timer.waitFor()
    await expect.poll(async () => (await timer.boundingBox())?.height ?? 99).toBeLessThan(20)
    await expect
      .poll(() =>
        overlaps(page, [
          '[role="timer"]',
          '[data-slot="prompt-text"]',
          '[data-slot="combat-meter"]',
          '[data-slot="home-stops"] button',
          '[data-slot="prompt-asker"]',
          '[data-slot="prompt-actions"] button',
        ]),
      )
      .toEqual([])
  })

for (const width of [390, 360])
  test(`the watchers' notice gives way to the question at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 })
    await page.goto('/dev/table?seats=2&watched=1&turn=you&prompt=priority')
    await page.locator('[data-region="controls"] [data-slot="pass-slot"] button').first().waitFor()
    const parts = [
      '[data-slot="watched-notice"] button',
      '[data-slot="prompt-text"]',
      '[data-slot="passing-note"]',
    ]
    await expect.poll(() => overlaps(page, parts)).toEqual([])
    await expect(page.locator('[data-region="controls"] [data-slot="prompt-text"]')).toBeVisible()
  })

test('a phone on its side shows the cards among the targets', async ({ page }) => {
  await page.setViewportSize({ width: 844, height: 390 })
  await page.goto('/dev/table?seats=4&prompt=targets')
  const row = page.locator('[data-slot="choice-overlay"] [data-slot="card-row"]')
  await row.waitFor()
  await expect
    .poll(() =>
      row.evaluate((cards) => {
        const card = cards.querySelector('button[data-candidate]')
        return card === null ? 0 : cards.getBoundingClientRect().bottom - card.getBoundingClientRect().top
      }),
    )
    .toBeGreaterThan(50)
})

for (const [width, height] of [
  [390, 844],
  [844, 390],
] as const)
  test(`the button that advises a teammate stands whole at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.goto('/dev/table?seats=4&teams=2hg&prompt=consult')
    const button = page.locator('[data-consult]')
    await button.waitFor()
    await expect
      .poll(() =>
        button.evaluate((one) => {
          const box = one.getBoundingClientRect()
          const points = [
            [box.left + 3, box.top + 3],
            [box.right - 3, box.top + 3],
            [box.left + 3, box.bottom - 3],
            [box.right - 3, box.bottom - 3],
          ] as const
          return points.filter(([x, y]) => one.contains(document.elementFromPoint(x, y))).length
        }),
      )
      .toBe(4)
  })

test('a phone on its side keeps the words of Undo whole beside what the stack does', async ({ page }) => {
  await page.setViewportSize({ width: 844, height: 390 })
  await page.goto('/dev/table?seats=4&turn=you&prompt=priority-respond&takeback=1')
  const undo = page.locator('[data-slot="take-back"] button').first()
  await expect.poll(async () => (await undo.boundingBox())?.width ?? 0).toBeGreaterThan(125)
  await expect(page.locator('[data-region="controls"] [data-slot="stack-note"]')).toBeHidden()
})

test('a phone on its side has what the stack does or the watchers, never one over the other', async ({
  page,
}) => {
  await page.setViewportSize({ width: 844, height: 390 })
  await page.goto('/dev/table?seats=2&watched=1&prompt=priority-respond')
  await page.locator('[data-region="controls"] [data-slot="stack-note"]').waitFor()
  await expect(page.locator('[data-slot="watched-notice"]')).toBeHidden()
})

test('an empty stack gives its place to the passing line of a question', async ({ page }) => {
  await page.goto('/dev/table?seats=2&turn=you&prompt=priority-main')
  const chip = page.locator('[data-slot="bar-stack"]')
  await expect(chip).toHaveText('Stack 0')
  await expect(chip).toBeVisible()
  // The server passes for a seat and asks it again: the line stands beside the question.
  await page
    .locator('[data-slot="yield-slot"]')
    .evaluate((slot) => slot.append('Passing until the end of turn'))
  await expect(chip).toBeHidden()
})

test('what waits below the top of the stack keeps its line in the dock, however long the top item is', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&crowd=1`)
  const next = page.locator('[data-slot="note-next"]')
  await expect(next).toBeVisible()
  const places = await next.evaluate((line) => {
    const words = line.previousElementSibling
    if (words === null) throw new Error('no words over the line')
    return ['Flying.', 'Draw a card. '.repeat(6), 'Draw a card. '.repeat(20)].map((text) => {
      words.textContent = text
      const note = line.parentElement?.getBoundingClientRect()
      const box = line.getBoundingClientRect()
      return [Math.round(box.top), box.bottom <= (note?.bottom ?? 0) + 1]
    })
  })
  expect(new Set(places.map(String)).size, JSON.stringify(places)).toBe(1)
  expect(places[0]?.[1]).toBe(true)
})
