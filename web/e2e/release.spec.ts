// Goal: a page opened before a release goes on. When a part of its code is no longer served it takes the new page by itself and stands at the same question in the same seat; with an answer half given or a line typed it first says so, and loads once that is done, so neither is lost.
import { expect, test } from './test'
import type { Browser, BrowserContext, Page } from '@playwright/test'
import { createAndJoin, everyoneReady } from './lobby'
import type { Player } from './lobby'

/** The files of the build that is gone, asked for since the release. */
interface Release {
  missing: string[]
  loads: number
}

/**
 * Releases a new version under the pages of `context`: the files of the old build are gone and the page names another
 * entry, until a tab loads its page again.
 */
async function release(context: BrowserContext): Promise<Release> {
  const seen: Release = { missing: [], loads: 0 }
  await context.route(
    (url) => url.pathname === '/' || url.pathname.startsWith('/assets/') || url.pathname.startsWith('/game'),
    async (route, request) => {
      if (request.isNavigationRequest()) {
        seen.loads += 1
        return route.continue()
      }
      if (seen.loads > 0) return route.continue()
      const { pathname } = new URL(request.url())
      if (pathname.startsWith('/assets/')) {
        seen.missing.push(pathname)
        return route.fulfill({ status: 404, body: 'not found' })
      }
      const response = await route.fetch()
      return route.fulfill({
        response,
        body: (await response.text()).replace(/\/assets\/index-[^"]+\.js/, '/assets/index-released.js'),
      })
    },
  )
  return seen
}

const emoji = (page: Page) => page.getByRole('button', { name: 'Emoji', exact: true })
const note = (page: Page) => page.locator('[data-slot="new-page"]')
const line = (page: Page) => page.getByPlaceholder('Say something')
const hand = (page: Page) => page.locator('[data-area="hand"] [data-object-id]')
const answer = (page: Page, name: string) =>
  page.locator('[data-decision]').getByRole('button', { name, exact: true }).first()

/** Two seats at their opening hands, a new version released since, Ada's chat open. */
async function released(browser: Browser): Promise<{ ada: Player; players: Player[]; out: Release }> {
  const players = await createAndJoin(
    browser,
    [
      { name: 'Ada', deck: 'mono-green' },
      { name: 'Bo', deck: 'mono-red' },
    ],
    undefined,
    { width: 1400, height: 900 },
  )
  const ada = players[0]
  if (ada === undefined) throw new Error('a seat expected')
  await everyoneReady(players)
  await ada.page.getByRole('tab', { name: /^Chat/ }).click()
  await expect(emoji(ada.page)).toBeVisible()
  await expect(hand(ada.page)).toHaveCount(7)
  // What the table loads while it is idle is in; the emoji are not.
  await ada.page.waitForLoadState('networkidle')
  return { ada, players, out: await release(ada.context) }
}

async function closed(players: readonly Player[]): Promise<void> {
  expect(players.flatMap((player) => player.errors)).toEqual([])
  for (const { context } of players) await context.close()
}

test('takes the new page by itself at a question nobody has begun to answer', async ({ browser }) => {
  const { ada, players, out } = await released(browser)
  const { page } = ada
  await emoji(page).click()
  await expect.poll(() => out.loads).toBe(1)
  expect(out.missing.length).toBeGreaterThan(0)
  await expect(page.getByRole('heading', { name: 'Opening hands' })).toBeVisible()
  await expect(answer(page, 'Keep')).toBeEnabled()
  await expect(hand(page)).toHaveCount(7)
  await page.getByRole('tab', { name: /^Chat/ }).click()
  await emoji(page).click()
  await expect(page.locator('[data-slot="emoji-picker"]')).toBeVisible()
  await closed(players)
})

test('keeps a line half typed, says so, and loads once it is sent', async ({ browser }) => {
  const { ada, players, out } = await released(browser)
  const { page } = ada
  await line(page).fill('good luck')
  await emoji(page).click()
  await expect(note(page)).toContainText('A new version is out')
  await expect(note(page).getByRole('button', { name: 'Load now' })).toBeVisible()
  await expect(line(page)).toHaveValue('good luck')
  expect(out.loads).toBe(0)
  await line(page).press('Enter')
  await expect.poll(() => out.loads).toBe(1)
  await expect(note(page)).toHaveCount(0)
  await page.getByRole('tab', { name: /^Chat/ }).click()
  await expect(page.locator('[data-slot="chat-line"]')).toContainText(['good luck'])
  await closed(players)
})

test('keeps an answer half given, says so, and loads once it is given', async ({ browser }) => {
  const { ada, players, out } = await released(browser)
  const { page } = ada
  const bo = players[1]
  if (bo === undefined) throw new Error('a second seat expected')
  await answer(page, 'Mulligan').click()
  await answer(bo.page, 'Keep').click()
  await answer(page, 'Keep').click()
  const bottom = page.locator('[data-decision="BottomCards"]').first()
  await expect(bottom).toContainText('0 of 1')
  await page.locator(`ul[aria-label="Ada's hand"] button[data-object-id]`).first().click()
  await expect(bottom).toContainText('1 of 1')
  await emoji(page).click()
  await expect(note(page)).toContainText('A new version is out')
  await page.waitForTimeout(2000)
  expect(out.loads).toBe(0)
  await expect(bottom).toContainText('1 of 1')
  await answer(page, 'Confirm').click()
  await expect.poll(() => out.loads).toBe(1)
  await expect(page.locator('[data-area="hand"] [data-object-id]')).toHaveCount(6)
  await closed(players)
})
