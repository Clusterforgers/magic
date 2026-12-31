// Goal: names as long as an account may have them push nothing out of the window: the links of a new game, a spectator's dock, the replay and the statistics after the game hold every control in reach, cut no line and never scroll sideways, the best moments on the end screen are read whole, and the moments of a replay keep their row, on a phone each way up, a low window and a laptop.
import { expect, test } from './test'
import type { Browser, Page } from '@playwright/test'
import { ACCOUNTS_DATABASE_URL, ACCOUNTS_WEB_URL } from './ports'
import { reach } from './reachAudit'

test.skip(
  ACCOUNTS_DATABASE_URL === undefined,
  'set E2E_DATABASE_URL to an empty scratch database to run this',
)

const SIZES = [
  { width: 390, height: 844 },
  { width: 844, height: 390 },
  { width: 700, height: 450 },
  { width: 1400, height: 900 },
]

/** A page of an account whose name is as long as names get. */
async function visitor(browser: Browser, who: string): Promise<Page> {
  const context = await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })
  const username = `${who}_very_long_name_`.padEnd(26, 'x') + Math.random().toString(36).slice(2, 8)
  const made = await context.request.post('/api/auth/register', {
    headers: { origin: ACCOUNTS_WEB_URL },
    data: { username, password: 'correct horse battery' },
  })
  expect(made.ok(), await made.text()).toBe(true)
  return context.newPage()
}

/** Holds the page as it stands to every size; a table fits its window, a page scrolls down. */
async function holds(page: Page, what: string, fits: boolean): Promise<void> {
  const broken: string[] = []
  for (const size of SIZES) {
    await page.setViewportSize(size)
    const found = async (): Promise<string[]> => {
      const ask = {
        exempt: fits ? ['[data-region="hand"]', '[data-slot="card-face"]'] : [],
        overlays: ['[data-slot="popover-content"]', '[role="dialog"]'],
        scrolls: !fits,
      }
      return (await page.evaluate(reach, ask)).findings
    }
    // The page settles after a change of its size: only what is still there a second later is a fault.
    const deadline = Date.now() + 1500
    let last = await found()
    while (last.length > 0 && Date.now() < deadline) {
      await page.waitForTimeout(150)
      last = await found()
    }
    if (last.length > 0) broken.push(`${size.width}x${size.height}: ${last.join('; ')}`)
  }
  expect.soft(broken, what).toEqual([])
}

test('no page of a game is pushed out of the window by long names', async ({ browser }) => {
  test.setTimeout(150_000)
  const [ada, bo, eve] = await Promise.all([
    visitor(browser, 'ada'),
    visitor(browser, 'bo'),
    visitor(browser, 'eve'),
  ])
  await ada.goto('/new')
  await ada.getByRole('radio', { name: /^Normal/ }).check()
  await ada.getByText('Advanced', { exact: true }).click()
  await ada.getByRole('checkbox', { name: 'Give every seat its own link' }).check()
  await ada.getByRole('button', { name: 'Create game' }).click()
  const links = ada.getByRole('list', { name: 'Seat links' }).locator('a[data-share-link]')
  await expect(links).toHaveCount(2)
  const second = (await links.nth(1).getAttribute('href')) ?? ''
  await test.step('the links', () => holds(ada, 'the links of a new game', false))

  await ada.getByRole('button', { name: /^Open my seat/ }).click()
  await bo.goto(second)
  for (const page of [ada, bo]) await page.getByRole('button', { name: 'Ready', exact: true }).click()
  for (const page of [ada, bo]) await page.getByRole('button', { name: 'Keep', exact: true }).click()
  const game = new URL(ada.url()).pathname.split('/').at(-1) ?? ''
  await eve.goto(`/watch/${game}`)
  await expect(eve.getByRole('group', { name: 'Watch from' })).toBeVisible()
  await test.step('the spectator', () => holds(eve, "a spectator's dock", true))

  await bo.getByRole('button', { name: 'Table menu' }).click()
  await bo.getByRole('button', { name: 'Concede', exact: true }).click()
  await bo.getByRole('alertdialog').getByRole('button', { name: 'Concede', exact: true }).click()
  await expect(ada.locator('[data-end]').first()).toBeVisible()
  const best = ada.getByRole('list', { name: 'Best moments of this game' })
  await expect(best.getByRole('link').first()).toBeAttached({ timeout: 15_000 })
  // A moment is read whole where it stands: no longer than the row, its words on two lines.
  for (const size of SIZES) {
    await ada.setViewportSize(size)
    await expect
      .poll(
        () =>
          best.evaluate((row) =>
            [...row.querySelectorAll('a')].flatMap((link) => {
              const words = link.querySelector('.line-clamp-2') ?? link
              const whole = words.scrollHeight <= words.clientHeight + 1 && words.clientWidth > 0
              return link.offsetWidth <= row.clientWidth && whole ? [] : [link.textContent]
            }),
          ),
        `the best moments at ${size.width}x${size.height}`,
      )
      .toEqual([])
  }
  await ada.goto(`/replay/${game}`)
  const moments = ada.getByRole('list', { name: 'Moments' })
  await expect(moments).toBeAttached()
  // Beside the ways back to the table the moments keep the width to read one and scroll to the next.
  for (const size of SIZES) {
    await ada.setViewportSize(size)
    await expect
      .poll(() => moments.evaluate((list) => list.clientWidth), `moments at ${size.width}x${size.height}`)
      .toBeGreaterThanOrEqual(140)
  }
  await ada.goto('/stats')
  await expect(ada.getByText(/^Last game/)).toBeVisible()
  await test.step('the statistics', () => holds(ada, 'the statistics', false))
})
