// Goal: on a real server and database a player opens their finished game's replay, plays on from a turn of it against a bot and sits at once in a running game of their own with the hand they had, the old game's replay stays as it was, My games and the end screen say where the new game comes from and lead back to that step; with a friend invited it opens a lobby with a link instead, at 1400 and 390 px.
import { expect, test } from './test'
import type { Browser, BrowserContext, Page } from '@playwright/test'
import { ACCOUNTS_DATABASE_URL, ACCOUNTS_WEB_URL } from './ports'

test.skip(
  ACCOUNTS_DATABASE_URL === undefined,
  'set E2E_DATABASE_URL to an empty scratch database to run this',
)

const PASSWORD = 'correct horse battery'

const unique = (prefix: string): string => `${prefix}_${Math.random().toString(36).slice(2, 8)}`

interface Visitor {
  context: BrowserContext
  page: Page
  errors: string[]
}

async function visitor(browser: Browser, name: string): Promise<Visitor> {
  const context = await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })
  const page = await context.newPage()
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/register')
  await page.getByLabel('Username').fill(name)
  await page.getByLabel('Password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Create account' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
  return { context, page, errors }
}

/** A duel of the two that `loser` conceded once the hands were kept; answers its id. */
async function finished(host: Page, loser: Page): Promise<string> {
  await host.goto('/new')
  await host.getByRole('radio', { name: /^Normal/ }).check()
  await expect(host.getByRole('form', { name: 'Create a game' })).toBeVisible()
  await host.getByText('Advanced', { exact: true }).click()
  await host.getByRole('checkbox', { name: 'Give every seat its own link' }).check()
  await host.getByRole('button', { name: 'Create game' }).click()
  const links = host.getByRole('list', { name: 'Seat links' }).locator('a[data-share-link]')
  await expect(links).toHaveCount(2)
  const link = await links.nth(1).getAttribute('href')
  await host.getByRole('button', { name: /^Open my seat/ }).click()
  await expect(host.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
  const game = new URL(host.url()).pathname.split('/').at(-1) ?? ''
  await loser.goto(link ?? '')
  await expect(loser.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
  for (const page of [host, loser]) await page.getByRole('button', { name: 'Ready', exact: true }).click()
  for (const page of [host, loser]) await page.getByRole('button', { name: 'Keep', exact: true }).click()
  for (const page of [host, loser])
    await expect(page.getByRole('heading', { name: 'Opening hands' })).toHaveCount(0)
  await concede(loser)
  await expect(host.locator('[data-end]')).toBeVisible({ timeout: 15_000 })
  return game
}

async function concede(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Table menu' }).click()
  await page.getByRole('button', { name: 'Concede', exact: true }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Concede', exact: true }).click()
}

const hand = (page: Page) => page.locator('[data-region="hand"] [data-slot="hand-slot"]:not([data-back])')

for (const width of [1400, 390]) {
  test(`a finished game is played on from its replay at ${width} px`, async ({ browser }) => {
    test.setTimeout(120_000)
    const [ada, bo] = [await visitor(browser, unique('ada')), await visitor(browser, unique('bo'))]
    try {
      const game = await finished(ada.page, bo.page)
      await ada.page.setViewportSize({ width, height: width === 390 ? 844 : 900 })
      await ada.page.goto(`/replay/${game}?step=1`)
      await expect(hand(ada.page).first()).toBeVisible()
      const held = await hand(ada.page).count()

      // Against a bot it begins at once, with the hand of that moment.
      await ada.page.getByRole('button', { name: /^Play on/ }).click()
      const window = ada.page.getByRole('dialog')
      await window.getByRole('button', { name: 'Play', exact: true }).click()
      await expect(ada.page).toHaveURL(/\/game\//)
      const next = new URL(ada.page.url()).pathname.split('/').at(-1) ?? ''
      expect(next).not.toBe(game)
      await expect(ada.page.getByRole('region', { name: 'Game table' })).toBeVisible()
      await expect(ada.page.getByRole('heading', { name: 'Opening hands' })).toHaveCount(0)
      await expect.poll(() => hand(ada.page).count()).toBeGreaterThanOrEqual(held)

      // The end screen leads back to the step, and so does the row in My games.
      await concede(ada.page)
      await expect(ada.page.locator('[data-end]')).toBeVisible({ timeout: 15_000 })
      await ada.page.getByRole('link', { name: 'Back to that turn' }).click()
      await expect(ada.page).toHaveURL(new RegExp(`/replay/${game}\\?.*step=1`))
      await ada.page.goto('/games')
      await expect(ada.page.getByText(/^From .* of an earlier game$/).first()).toBeVisible()

      // With a friend it waits in a lobby that says where it begins.
      await ada.page.goto(`/replay/${game}?step=1`)
      await ada.page.getByRole('button', { name: /^Play on/ }).click()
      await window.getByRole('button', { name: 'Friend', exact: true }).click()
      await window.getByRole('button', { name: 'Invite a friend' }).click()
      await expect(ada.page.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
      await expect(ada.page.getByText(/From .* of an earlier game/).first()).toBeVisible()

      for (const { errors } of [ada, bo]) expect(errors).toEqual([])
    } finally {
      for (const { context } of [ada, bo]) await context.close()
    }
  })
}
