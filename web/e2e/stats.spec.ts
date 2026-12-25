// Goal: the stats pages (the circle, a player, two against each other, no games yet, a few games) meet WCAG A and AA by axe-core in both themes, never scroll sideways and keep 44 px press areas on a phone, at 1400x900, 1280x720 and 390x844; the keyboard walks from a card to its player and back and changes a side of two players; and the end screen keeps its buttons still while the awards arrive.
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import type { Page } from '@playwright/test'
import { account, answerFrom } from '../bench/lib/account.mjs'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const AXE = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8')
const PLACES = [
  ['', 'Stats'],
  ['?page=player&who=bela', 'bela'],
  ['?page=player', 'ada'],
  ['?page=versus', 'ada against bela'],
  ['?state=none', 'Stats'],
  ['?state=few', 'Stats'],
  ['?state=error', 'Stats'],
] as const

interface AxeRun {
  run(
    root: Document,
    options: object,
  ): Promise<{ violations: { id: string; nodes: { target: string[] }[] }[] }>
}

async function open(page: Page, search: string, title: string): Promise<void> {
  await page.goto(`${DEV_WEB_URL}/dev/stats${search}`)
  await expect(page.getByRole('heading', { level: 1, name: title, exact: true })).toBeVisible()
}

for (const colorScheme of ['dark', 'light'] as const)
  for (const [width, height] of [
    [1400, 900],
    [1280, 720],
    [390, 844],
  ] as const)
    test(`the stats pages have no fault in the ${colorScheme} theme at ${width}x${height}`, async ({
      browser,
    }) => {
      const context = await browser.newContext({
        viewport: { width, height },
        colorScheme,
        reducedMotion: 'reduce',
        hasTouch: width < 600,
      })
      for (const [search, title] of PLACES) {
        const page = await context.newPage()
        await open(page, search, title)
        const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
        expect(over, `${search} scrolls sideways`).toBeLessThanOrEqual(0)
        await page.evaluate(AXE)
        const faults = await page.evaluate(async () => {
          const { axe } = window as unknown as { axe: AxeRun }
          const found = await axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] })
          return found.violations.flatMap((one) =>
            one.nodes.map((node) => `${one.id}: ${node.target.join(' ')}`),
          )
        })
        expect(faults, search).toEqual([])
        if (width < 600) {
          const small = await page.locator('main li a, main button, main select').evaluateAll((all) =>
            all.flatMap((one) => {
              // The link of a card covers the whole card (`after:inset-0`).
              const box = (one.closest('article') ?? one).getBoundingClientRect()
              return box.height < 44 ? [`${one.textContent} ${box.height}`] : []
            }),
          )
          expect(small, search).toEqual([])
        }
        await page.close()
      }
      await context.close()
    })

test('the keyboard opens a player and comes back, and changes a side of two players', async ({ page }) => {
  await answerFrom(page, account())
  await page.goto(`${DEV_WEB_URL}/stats`)
  const card = page.getByRole('link', { name: 'bela', exact: true })
  await card.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'How bela plays' })).toBeVisible()
  await page.getByRole('main').getByRole('link', { name: 'Stats' }).focus()
  await page.keyboard.press('Enter')
  await page.getByRole('link', { name: /beats you the most/ }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'ada against dario' })).toBeVisible()
  await page.getByRole('combobox', { name: 'Second player' }).selectOption('bela')
  await expect(page).toHaveURL(/\/stats\/ada\/vs\/bela$/)
})

for (const [width, height] of [
  [1280, 720],
  [390, 844],
] as const)
  test(`the end screen holds still while the awards arrive at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    const world = account()
    await answerFrom(page, world)
    let release = (): void => undefined
    const counted = new Promise<void>((resolve) => {
      release = resolve
    })
    await page.route('**/api/stats/games/**', async (route) => {
      await counted
      const [status, json] = world.answer('GET', new URL(route.request().url()).pathname, null) ?? [404, {}]
      await route.fulfill({ status, json })
    })
    await page.goto(`${DEV_WEB_URL}/dev/table?result=won&seats=4`)
    await expect(page.getByText('Counting the awards…')).toBeAttached()
    const boxes = () =>
      page
        .locator('main section :is(h1, ul[aria-label="How each seat finished"], a, button)')
        .evaluateAll((all) =>
          all.map((one) => {
            const { x, y, width: w, height: h } = one.getBoundingClientRect()
            return [x, y, w, h].map(Math.round).join(' ')
          }),
        )
    const before = await boxes()
    release()
    await expect(page.getByRole('list', { name: 'Awards of this game' })).toBeVisible()
    expect(await boxes()).toEqual(before)
    await expect(page.getByRole('link', { name: 'Stats' }).last()).toBeInViewport({ ratio: 1 })
  })
