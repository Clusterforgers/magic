// Goal: a piece of feedback on a real server and database: a player writes it from the account menu, the admin alone reads it and plans it under a title of their own, the writer sees that title under Yours and never the plan's page, another player is offered the title and never the words, and "Me too" is counted for the admin.
import { expect, test } from './test'
import type { Browser, Page } from '@playwright/test'
import { makeAdmin } from './makeAdmin'
import { ACCOUNTS_DATABASE_URL, ACCOUNTS_WEB_URL } from './ports'

// Needs Postgres like accounts.spec.ts: skipped without E2E_DATABASE_URL.
test.skip(
  ACCOUNTS_DATABASE_URL === undefined,
  'set E2E_DATABASE_URL to an empty scratch database to run this',
)

const word = (): string => Math.random().toString(36).slice(2, 8)

/** A new account on a page of its own, at Play. */
async function player(browser: Browser, prefix: string): Promise<{ page: Page; name: string }> {
  const context = await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })
  const page = await context.newPage()
  const name = `${prefix}_${word()}`
  await page.goto('/register')
  await page.getByLabel('Username').fill(name)
  await page.getByLabel('Password').fill('correct horse battery')
  await page.getByRole('button', { name: 'Create account' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
  return { page, name }
}

/** Opens the feedback window from the account menu. */
async function openFeedback({ page, name }: { page: Page; name: string }) {
  await page.getByRole('navigation', { name: 'Account' }).getByRole('button', { name }).click()
  await page.getByRole('menuitem', { name: 'Feedback', exact: true }).click()
  const box = page.getByRole('dialog', { name: 'Feedback' })
  await expect(box).toBeVisible()
  return box
}

test('a piece is written, planned and answered, and its words stay with the writer and the admin', async ({
  browser,
}) => {
  const [ann, bob, admin] = [
    await player(browser, 'ann'),
    await player(browser, 'bob'),
    await player(browser, 'owner'),
  ]
  makeAdmin(admin.name)
  const about = `playmat ${word()}`
  const words = `please paint the ${about} black, <b>secretly</b>`
  const title = `Dark ${about}`

  const window = await openFeedback(ann)
  await window.getByRole('button', { name: 'An idea' }).click()
  await ann.page.keyboard.type(words)
  await window.getByRole('button', { name: 'Send' }).click()
  await window.getByRole('button', { name: 'See yours' }).click()
  await expect(window.getByRole('listitem').filter({ hasText: words })).toContainText('New')

  // Another player is told that the page is the admin's.
  await bob.page.goto('/feedback')
  await expect(bob.page.getByRole('heading', { level: 1 })).toContainText('Only an admin')

  await admin.page.goto('/feedback')
  const row = admin.page.getByRole('listitem').filter({ hasText: words })
  await expect(row).toContainText(ann.name)
  await row.getByRole('button', { name: 'Plan', exact: true }).click()
  await admin.page.keyboard.type(title)
  await admin.page.keyboard.press('Enter')
  await expect(row).toHaveCount(0)

  await ann.page.reload()
  const again = await openFeedback(ann)
  await again.getByRole('tab', { name: 'Yours' }).click()
  const answered = again.getByRole('listitem').filter({ hasText: words })
  await expect(answered).toContainText('Planned')
  await expect(answered).toContainText(title)

  await bob.page.goto('/')
  const theirs = await openFeedback(bob)
  await theirs.getByRole('button', { name: 'An idea' }).click()
  await bob.page.keyboard.type(`a dark ${about}`)
  await expect(theirs).toContainText(title)
  await expect(theirs).not.toContainText('secretly')
  await theirs.getByRole('button', { name: 'Me too' }).click()
  await expect(theirs).toContainText('Counted with the others.')

  await admin.page.reload()
  await admin.page.getByRole('button', { name: /^Planned/ }).click()
  await expect(admin.page.getByRole('listitem').filter({ hasText: title })).toContainText('2 players said it')
})
