// Goal: on a real server and database a finished game of two accounts reaches the stats pages (its last game, a card for each player, the two against each other), a stranger finds neither of them, and an account that hides its stats is found by nobody else.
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
  name: string
  context: BrowserContext
  page: Page
  errors: string[]
}

/** A browser of its own with a new account signed in. */
async function visitor(browser: Browser, prefix: string): Promise<Visitor> {
  const name = unique(prefix)
  const context = await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })
  const page = await context.newPage()
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/register')
  await page.getByLabel('Username').fill(name)
  await page.getByLabel('Password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Create account' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
  return { name, context, page, errors }
}

/** `host` and `guest` play a two-seat Normal game that ends when the guest concedes. */
async function playToTheEnd(host: Visitor, guest: Visitor): Promise<void> {
  await host.page.goto('/new')
  await host.page.getByRole('radio', { name: /^Normal/ }).check()
  await host.page.getByText('Advanced', { exact: true }).click()
  await host.page.getByRole('checkbox', { name: 'Give every seat its own link' }).check()
  await host.page.getByRole('button', { name: 'Create game' }).click()
  await expect(host.page.getByRole('heading', { name: 'Game created' })).toBeVisible()
  const links = host.page.getByRole('list', { name: 'Seat links' }).locator('a[data-share-link]')
  await expect(links).toHaveCount(2)
  const link = (await links.nth(1).getAttribute('href')) ?? ''
  await host.page.getByRole('button', { name: `Open my seat (${host.name})` }).click()
  await guest.page.goto(link)
  for (const { page } of [host, guest]) await page.getByRole('button', { name: 'Ready', exact: true }).click()
  for (const { page } of [host, guest]) await page.getByRole('button', { name: 'Keep', exact: true }).click()
  for (const { page } of [host, guest]) {
    await expect(page.getByRole('heading', { name: 'Opening hands' })).toHaveCount(0)
  }
  await guest.page.getByRole('button', { name: 'Table menu' }).click()
  await guest.page.getByRole('button', { name: 'Concede', exact: true }).click()
  await guest.page.getByRole('alertdialog').getByRole('button', { name: 'Concede', exact: true }).click()
  for (const { page } of [host, guest])
    await expect(page.locator('[data-end]')).toBeVisible({ timeout: 15_000 })
}

test('a finished game reaches the stats pages of its players and of nobody else', async ({ browser }) => {
  test.setTimeout(120_000)
  const ada = await visitor(browser, 'ada')
  const bo = await visitor(browser, 'bo')
  const eve = await visitor(browser, 'eve')
  try {
    await playToTheEnd(ada, bo)

    // The server counts a game after its end, so the page is asked again until it has it.
    await expect(async () => {
      await ada.page.goto('/stats')
      await expect(ada.page.getByRole('heading', { name: /^You won after \d+ turns?$/ })).toBeVisible({
        timeout: 2_000,
      })
    }).toPass({ timeout: 60_000 })
    await expect(ada.page.getByText(`Against ${bo.name}`, { exact: true })).toBeVisible()
    await expect(ada.page.getByRole('link', { name: 'Watch the replay', exact: true })).toBeVisible()
    await expect(ada.page.getByRole('heading', { name: 'You against…' })).toBeVisible()

    await bo.page.goto('/stats')
    await expect(bo.page.getByRole('heading', { name: new RegExp(`^${ada.name} won after`) })).toBeVisible()
    await bo.page.goto(`/stats/${ada.name}`)
    await expect(bo.page.getByRole('heading', { level: 1, name: ada.name })).toBeVisible()
    await bo.page.goto(`/stats/${bo.name}/vs/${ada.name}`)
    await expect(bo.page.locator('#versus-title')).toContainText(ada.name)

    // Somebody who never played with them meets an empty page, and no address tells more.
    await eve.page.goto('/stats')
    await expect(eve.page.getByText('No finished games yet')).toBeVisible()
    await eve.page.goto(`/stats/${ada.name}`)
    await expect(eve.page.getByRole('heading', { level: 1, name: 'No stats to see here' })).toBeVisible()

    // Ada hides hers: her own page stays, and Bo's says what it says to a stranger.
    await ada.page.goto('/settings')
    const share = ada.page.getByRole('switch', { name: /Show my stats to people I have played with/ })
    await expect(share).toBeChecked()
    await share.click()
    await expect(share).not.toBeChecked()
    await ada.page.goto('/stats')
    await expect(ada.page.getByRole('heading', { name: /^You won after/ })).toBeVisible()
    await bo.page.goto(`/stats/${ada.name}`)
    await expect(bo.page.getByRole('heading', { level: 1, name: 'No stats to see here' })).toBeVisible()
    await bo.page.goto('/stats')
    await expect(bo.page.getByRole('heading', { level: 1, name: 'Stats' })).toBeVisible()
    await expect(bo.page.getByRole('link', { name: new RegExp(ada.name) })).toHaveCount(0)

    for (const { errors } of [ada, bo, eve]) expect(errors).toEqual([])
  } finally {
    for (const { context } of [ada, bo, eve]) await context.close()
  }
})
