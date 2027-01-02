// Goal: on a real server and database a signed-in stranger watches a running game of two accounts from the side they choose and sees that hand alone, a player hides it in one press and shows it again, an account of the game watches the table only, the game ends when a seat concedes and the watcher is told, and the finished game replays to a seat, the stranger sees each seat's hand face up from that seat's side at 1400 and 390 px, and a visitor who is not signed in is asked to sign in.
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

async function visitor(browser: Browser): Promise<Visitor> {
  const context = await browser.newContext({ baseURL: ACCOUNTS_WEB_URL })
  const page = await context.newPage()
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  return { context, page, errors }
}

async function register(page: Page, username: string): Promise<void> {
  await page.goto('/register')
  await page.getByLabel('Username').fill(username)
  await page.getByLabel('Password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Create account' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
}

/** Creates a two-seat Normal game with a link for every seat as the signed-in user; answers the links. */
async function createGame(page: Page): Promise<string[]> {
  await page.goto('/new')
  await page.getByRole('radio', { name: /^Normal/ }).check()
  await expect(page.getByRole('form', { name: 'Create a game' })).toBeVisible()
  await page.getByText('Advanced', { exact: true }).click()
  await page.getByRole('checkbox', { name: 'Give every seat its own link' }).check()
  await page.getByRole('button', { name: 'Create game' }).click()
  await expect(page.getByRole('heading', { name: 'Game created' })).toBeVisible()
  const links = page.getByRole('list', { name: 'Seat links' }).locator('a[data-share-link]')
  await expect(links).toHaveCount(2)
  return links.evaluateAll((anchors) => anchors.map((anchor) => anchor.getAttribute('href') ?? ''))
}

test('a stranger watches a running game to its end, and the finished game replays from every seat with its hand', async ({
  browser,
}) => {
  test.setTimeout(120_000)
  const [ada, bo, eve, guest] = [
    await visitor(browser),
    await visitor(browser),
    await visitor(browser),
    await visitor(browser),
  ]
  try {
    const adaName = unique('ada')
    await register(ada.page, adaName)
    const links = await createGame(ada.page)
    await ada.page.getByRole('button', { name: `Open my seat (${adaName})` }).click()
    await expect(ada.page.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
    const game = new URL(ada.page.url()).pathname.split('/').at(-1) ?? ''
    await register(bo.page, unique('bo'))
    await bo.page.goto(links[1] ?? '')
    await expect(bo.page.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
    for (const { page } of [ada, bo]) await page.getByRole('button', { name: 'Ready', exact: true }).click()
    for (const { page } of [ada, bo]) await page.getByRole('button', { name: 'Keep', exact: true }).click()
    for (const { page } of [ada, bo]) {
      await expect(page.getByRole('heading', { name: 'Opening hands' })).toHaveCount(0)
    }

    // A signed-in stranger watches with no seat; nobody signed out does.
    await register(eve.page, unique('eve'))
    await eve.page.goto(`/watch/${game}`)
    await expect(eve.page.getByText(/^Watching from .+'s side$/)).toBeVisible()
    await expect(eve.page.getByRole('region', { name: 'Game table' })).toBeVisible()
    await expect(eve.page.getByRole('button', { name: 'Keep', exact: true })).toHaveCount(0)
    await guest.page.goto(`/watch/${game}`)
    await expect(guest.page.getByRole('heading', { name: 'Sign in to watch this game' })).toBeVisible()

    // The stranger changes sides, by the bar and by a key, and sees that hand and no other.
    const hand = eve.page.locator('[data-region="hand"] [data-slot="hand-slot"]:not([data-back])')
    const sides = eve.page.getByRole('group', { name: 'Watch from' })
    await expect(hand).toHaveCount(7)
    // A name of ten letters is read whole on its side: two sides share the width of the dock.
    await eve.page.setViewportSize({ width: 1400, height: 900 })
    const cut = (names: Element[]): (string | null)[] =>
      names.filter((name) => name.scrollWidth > name.clientWidth).map((name) => name.textContent)
    expect(await sides.locator('button .truncate').evaluateAll(cut)).toEqual([])
    // The account's own name is drawn by chance; one with wide letters has to fit at every run.
    const wide = await sides
      .locator('button .truncate')
      .nth(1)
      .evaluate((name) => {
        const own = name.textContent
        name.textContent = 'ada_gmcu4u'
        const fits = name.scrollWidth <= name.clientWidth
        name.textContent = own
        return fits
      })
    expect(wide, 'a name of ten letters, some wide, is read whole').toBe(true)
    // "Table" stands first, then the seats.
    await sides.getByRole('button').nth(2).click()
    await expect(sides.getByRole('button').nth(2)).toHaveAttribute('aria-pressed', 'true')
    await expect(hand).toHaveCount(7)
    await eve.page.keyboard.press('0')
    await expect(eve.page.getByText('Watching the table')).toBeVisible()
    await expect(hand).toHaveCount(0)
    await eve.page.keyboard.press('2')
    await expect(hand).toHaveCount(7)

    // Bo is told, hides the hand in one press, and shows it again at the eye.
    await bo.page.getByRole('button', { name: 'Hide my hand from spectators' }).click()
    await expect(eve.page.getByText(/keeps their hand hidden$/)).toBeVisible()
    await expect(hand).toHaveCount(0)
    await bo.page.getByRole('button', { name: /^1 person is watching/ }).click()
    await bo.page.getByRole('switch', { name: 'Spectators see my hand' }).click()
    await bo.page.keyboard.press('Escape')
    await expect(hand).toHaveCount(7)

    // An account of the game watches the table only.
    const own = await ada.context.newPage()
    await own.goto(`/watch/${game}`)
    await expect(own.getByText(/^You have had a seat in this game/)).toBeVisible()
    await expect(own.getByRole('group', { name: 'Watch from' })).toHaveCount(0)
    await own.close()

    // Bo concedes; both seats and the watcher see the end.
    await bo.page.getByRole('button', { name: 'Table menu' }).click()
    await bo.page.getByRole('button', { name: 'Concede', exact: true }).click()
    await bo.page.getByRole('alertdialog').getByRole('button', { name: 'Concede', exact: true }).click()
    for (const { page } of [ada, bo, eve]) {
      await expect(page.locator('[data-end]')).toBeVisible({
        timeout: 15_000,
      })
    }

    // The replay opens for a seat and asks a guest to sign in.
    await ada.page.goto(`/replay/${game}`)
    await expect(ada.page.getByLabel('Replay', { exact: true })).toBeVisible()
    // The game is over, so the stranger may see any seat's hand: the first seat's and the second's, at both widths.
    const faceUp = eve.page.locator('[data-region="hand"] [data-slot="hand-slot"]:not([data-back])')
    for (const width of [1400, 390]) {
      await eve.page.setViewportSize({ width, height: 900 })
      await eve.page.goto(`/replay/${game}`)
      await expect(eve.page.getByLabel('Replay', { exact: true })).toBeVisible()
      await expect(eve.page.getByLabel('Seen from')).toHaveValue('0')
      // A phone has no button for it: the end of the line of time is a key or a press away.
      if (width > 640) await eve.page.getByRole('button', { name: 'Last step' }).click()
      else await eve.page.keyboard.press('End')
      await expect(faceUp).not.toHaveCount(0)
      await eve.page.getByLabel('Seen from').selectOption('1')
      await expect(eve.page.getByText(/’s view…$/)).toHaveCount(0)
      await expect(faceUp).not.toHaveCount(0)
    }
    await guest.page.goto(`/replay/${game}`)
    await expect(guest.page.getByText('Sign in to watch replays')).toBeVisible()

    for (const { errors } of [ada, bo, eve, guest]) expect(errors).toEqual([])
  } finally {
    for (const { context } of [ada, bo, eve, guest]) await context.close()
  }
})
