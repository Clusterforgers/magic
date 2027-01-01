// Goal: on a real server and database a player finds the ten cards of the week from the start page, reads through them with the keyboard and the mouse to the end, "Not sure" among the answers; a second player gets other cards; the end is there on another device; and an invitation that was put away stays away on every device.
import { execFileSync } from 'node:child_process'
import { expect, test } from './test'
import type { Browser, Page } from '@playwright/test'
import { ACCOUNTS_DATABASE_URL, ACCOUNTS_WEB_URL } from './ports'

// Needs Postgres like accounts.spec.ts: skipped without E2E_DATABASE_URL.
test.skip(
  ACCOUNTS_DATABASE_URL === undefined,
  'set E2E_DATABASE_URL to an empty scratch database to run this',
)

const PASSWORD = 'correct horse battery'
const word = (): string => Math.random().toString(36).slice(2, 8)

test.beforeAll(() => {
  test.setTimeout(600_000)
  execFileSync('cargo', ['run', '--quiet', '-p', 'mtg-server', '--example', 'read_seed'], {
    cwd: '..',
    env: { ...process.env, DATABASE_URL: ACCOUNTS_DATABASE_URL },
    stdio: 'pipe',
  })
})

/** A new account on a page of its own, at Play. */
async function player(browser: Browser, prefix: string): Promise<{ page: Page; name: string }> {
  const page = await (await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })).newPage()
  const name = `${prefix}_${word()}`
  await page.goto('/register')
  await page.getByLabel('Username').fill(name)
  await page.getByLabel('Password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Create account' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
  return { page, name }
}

/** Another device of an account, at Play. */
async function device(browser: Browser, name: string): Promise<Page> {
  const page = await (await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })).newPage()
  await page.goto('/login')
  await page.getByLabel('Username').fill(name)
  await page.getByLabel('Password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Sign in', exact: true }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
  return page
}

const invitation = (page: Page) => page.getByRole('link', { name: 'Check 10 cards: do they play right?' })
const cardsOf = async (page: Page): Promise<string[]> => {
  const rows = page.getByRole('navigation', { name: 'Cards to review' }).locator('[data-item]')
  await expect(rows).toHaveCount(10)
  return rows.evaluateAll((found) => found.map((row) => row.getAttribute('data-item') ?? ''))
}

test('two players read their own ten cards of the week, one of them to the end', async ({ browser }) => {
  test.setTimeout(180_000)
  const [ann, bob] = [await player(browser, 'ann'), await player(browser, 'bob')]
  await invitation(ann.page).click()
  await expect(ann.page.getByRole('heading', { level: 1, name: 'Your cards this week' })).toBeVisible()
  await invitation(bob.page).click()
  const [hers, his] = [await cardsOf(ann.page), await cardsOf(bob.page)]
  expect(hers.filter((id) => his.includes(id))).toEqual([])

  const progress = ann.page.getByRole('progressbar', { name: 'Review progress' })
  for (const [at, id] of hers.entries()) {
    const card = ann.page.locator(`[data-slot="read-card"][data-oracle-id="${id}"]`)
    await expect(card).toBeVisible()
    await expect(progress).toHaveAttribute('aria-valuetext', `${at} of 10 reviewed`)
    if (at % 3 === 0) {
      await ann.page.keyboard.press('n')
    } else if (at % 3 === 1) {
      await expect(card.getByRole('button', { name: /^Reads right/ })).toHaveAttribute(
        'aria-disabled',
        'false',
      )
      await ann.page.keyboard.press('c')
    } else {
      const wrong = card.getByRole('button', { name: /^Reads wrong/ })
      await expect(wrong).toHaveAttribute('aria-disabled', 'false')
      await wrong.click()
      await ann.page.keyboard.type('it draws one card too many')
      await card.getByRole('button', { name: /^Send/ }).click()
    }
  }
  const end = ann.page.getByRole('heading', { level: 2, name: 'Your 10 cards are done. Thank you!' })
  await expect(end).toBeVisible()
  await ann.page.getByRole('link', { name: 'Back to Play' }).click()
  await expect(ann.page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
  await expect(invitation(ann.page)).toHaveCount(0)

  // Another device of hers knows the end, and his cards stayed his.
  const phone = await device(browser, ann.name)
  await phone.goto('/review')
  await expect(phone.getByRole('heading', { level: 2, name: /Thank you/ })).toBeVisible()
  await bob.page.reload()
  expect(await cardsOf(bob.page)).toEqual(his)

  await bob.page.goto('/')
  await bob.page.getByRole('button', { name: 'Put away until next week' }).click()
  await expect(invitation(bob.page)).toHaveCount(0)
  const other = await device(browser, bob.name)
  for (const page of [bob.page, other]) {
    const listed = page.waitForResponse((answer) => answer.url().endsWith('/api/reads/share'))
    await page.reload()
    await listed
    await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
    await expect(invitation(page)).toHaveCount(0)
  }
})
