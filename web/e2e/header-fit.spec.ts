// Goal: the site header of a guest, an account and the admin fits at 1920, 1440, 1280, 1024, 768, 390 and 360 px wide: nothing in it is cut off or scrolls sideways, Create, the theme and the account stay in the window, and every tab of the variant is either in the row or under More (from 1280 px only the rare ones), whose menu fits too. Each width is a fresh context of its own, so no page is resized under a click. The table's own bar holds every button at 1400, 1280, 1100 and 1024 px beside the open column, with house rules, a boss's phase pill, long names and people who watch.
import { expect, test } from './test'
import type { Browser, Page } from '@playwright/test'
import { measure, problemsOf, TEXT_FLOOR } from './layoutAudit'
import type { Ask } from './layoutAudit'
import { DEV_WEB_URL, WEB_URL } from './ports'

const WIDTHS = [1920, 1440, 1280, 1024, 768, 390, 360] as const

const GUEST_TABS = ['Play', 'Precons', 'Learn']
const ACCOUNT_TABS = [
  'Play',
  'Precons',
  'Decks',
  'My games',
  'Stats',
  'Tournaments',
  'Delves',
  'Card support',
  'Learn',
  'Review cards',
]
/** The tabs of an account that are under More at every width. */
const RARE = ['Learn', 'Review cards']

/** A header variant: who is signed in, if anyone, and what the header must show. */
interface Variant {
  name: string
  /** The answer of `GET /api/auth/me`: an account, or null for a guest. */
  me: { id: string; username: string; is_admin: boolean } | null
  tabs: string[]
  /** The account control: the menu of an account, Sign in for a guest. */
  account: string
}

// The longest names break a header first.
const VARIANTS: Variant[] = [
  { name: 'signed out', me: null, tabs: GUEST_TABS, account: 'nav[aria-label="Account"] a[href="/login"]' },
  {
    name: 'signed in',
    me: { id: 'header-fit', username: 'long_layout_account_name', is_admin: false },
    tabs: ACCOUNT_TABS,
    account: 'nav[aria-label="Account"] button',
  },
  {
    name: 'admin',
    me: { id: 'header-fit-admin', username: 'long_layout_admin_name_x', is_admin: true },
    tabs: ACCOUNT_TABS,
    account: 'nav[aria-label="Account"] button',
  },
]

/** A page of its own at `width`, signed in as `variant` says (the server of this run has no accounts), at Play. */
async function headerAt(browser: Browser, variant: Variant, width: number): Promise<Page> {
  const context = await browser.newContext({ baseURL: WEB_URL, viewport: { width, height: 800 } })
  // The account's own lists (preferences, decks, reads) answer "no accounts" or "sign in first" on this server, which
  // would sign the page out; they answer "not found" instead.
  await context.route('**/api/**', async (route) => {
    const response = await route.fetch()
    const body = response.ok() ? '' : await response.text()
    if (variant.me === null || !/accounts_unavailable|unauthenticated/.test(body))
      return route.fulfill({ response })
    return route.fulfill({
      status: 404,
      contentType: 'application/json',
      body: JSON.stringify({ error: 'not_found', message: 'Not here.' }),
    })
  })
  await context.route('**/api/auth/me', (route) =>
    variant.me === null
      ? route.fulfill({
          status: 401,
          contentType: 'application/json',
          body: JSON.stringify({ error: 'unauthenticated', message: 'Sign in first.' }),
        })
      : route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(variant.me) }),
  )
  const page = await context.newPage()
  await page.goto('/')
  await page.locator(variant.account).first().waitFor()
  if (variant.me !== null)
    await page
      .locator('[data-measure="tab"]')
      .nth(ACCOUNT_TABS.length - 1)
      .waitFor({ state: 'attached' })
  await page.evaluate(() => document.fonts.ready.then(() => undefined))
  return page
}

/** The header's problems in the page as it stands, judged by the layout gate's rules; with a menu open, which lies over the page, only what is cut off or scrolls. */
async function headerProblems(page: Page, variant: Variant, menuOpen = false): Promise<string[]> {
  const ask: Ask = {
    actions: menuOpen
      ? {}
      : {
          Create: 'header a[href="/new"]',
          Theme: 'header button[aria-label^="Theme"]',
          Account: variant.account,
        },
    reveal: false,
    exempt: [],
    floor: TEXT_FLOOR,
  }
  return problemsOf(await page.evaluate(measure, ask), { fits: false })
}

for (const variant of VARIANTS) {
  test(`the ${variant.name} header fits at every width and offers every tab`, async ({ browser }) => {
    test.setTimeout(120_000)
    const broken: string[] = []
    for (const width of WIDTHS) {
      const page = await headerAt(browser, variant, width)
      const nav = page.getByRole('navigation', { name: 'Main' })
      const more = nav.getByRole('button', { name: /^More pages/ })
      // The row settles once the ruler has measured the tabs in the page's own fonts.
      await expect.poll(() => headerProblems(page, variant), { timeout: 4_000 }).toEqual([])
      const row = (await nav.getByRole('link').allTextContents()).filter((name) => name !== 'Create')
      let menu: string[] = []
      if (await more.isVisible()) {
        await more.click()
        const items = page.getByRole('menuitem')
        await items.first().waitFor()
        menu = await items.allTextContents()
        const open = await headerProblems(page, variant, true)
        if (open.length > 0) broken.push(`${width} menu open: ${open.join('; ')}`)
        await page.keyboard.press('Escape')
        await expect(more).toBeFocused()
      }
      const names = [...row, ...menu].map((name) => name.replace(/\d+\+?$/, '').trim())
      if (names.join('|') !== variant.tabs.join('|')) broken.push(`${width}: tabs ${names.join(', ')}`)
      const extra = menu.filter((name) => !RARE.some((rare) => name.startsWith(rare)))
      if (width >= 1280 && extra.length > 0) broken.push(`${width}: More holds ${extra.join(', ')}`)
      await page.context().close()
    }
    expect(broken).toEqual([])
  })
}

test('More opens from the keyboard and leads to a page it holds', async ({ browser }) => {
  const page = await headerAt(browser, VARIANTS[1] as Variant, 390)
  const more = page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^More pages/ })
  await more.focus()
  await page.keyboard.press('Enter')
  const delves = page.getByRole('menuitem', { name: 'Delves' })
  await expect(page.getByRole('menuitem').first()).toBeFocused()
  await delves.focus()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/\/delves$/)
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(more).toHaveAccessibleName(/the current page is one of them/)
})

for (const width of [1400, 1280, 1100, 1024]) {
  test(`the bar of a crowded table keeps its menu in the window at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 720 })
    for (const scene of ['seats=4&boss=1', 'seats=4&boss=1&names=long&watched=2', 'seats=4&names=long']) {
      await page.goto(`${DEV_WEB_URL}/dev/table?${scene}&rules=1`)
      const bar = page.locator('[data-region="bar"]')
      await expect(bar.locator('[data-slot="table-rules"]')).toBeVisible()
      // The effects menu of the development table is no part of a game's bar.
      await page.addStyleTag({ content: '[data-slot="bar-tools"] { display: none }' })
      await expect
        .poll(
          () =>
            bar.evaluate((element) => {
              const inside = element.getBoundingClientRect()
              const badge = element.querySelector('[data-slot="turn-badge"] h2')?.getBoundingClientRect()
              const next = element
                .querySelector('[data-slot="turn-badge"]')
                ?.nextElementSibling?.getBoundingClientRect()
              const over = badge !== undefined && next !== undefined && badge.right > next.left + 0.5
              const past = [...element.querySelectorAll('button')]
                .filter((button) => button.getBoundingClientRect().width > 0)
                .filter((button) => button.getBoundingClientRect().right > inside.right + 0.5)
                .map((button) => button.getAttribute('aria-label') ?? button.textContent)
              return over ? [...past, 'the turn badge lies over what follows it'] : past
            }),
          { message: `${scene}: buttons past the end of the bar` },
        )
        .toEqual([])
    }
  })
}
