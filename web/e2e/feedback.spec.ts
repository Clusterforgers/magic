// Goal: the feedback window opens from the table's menu in every mode of the table, for a guest and at a phone held either way, a small laptop and a desktop: it stays inside the window, the page never scrolls, the table under it stands where it stood, and the answers of every question stay free of it, from a small laptop on the hand too, and on a phone on its side the main answer; a question open at the table is still there and still answered beside the window, its keys stay quiet while somebody writes, words written there are there again after closing and after a reload, and what is sent holds the page and the moment and never an address. The admin's page shows a hostile text as text and never scrolls sideways.
import { expect, test } from './test'
import type { Browser, Page } from '@playwright/test'
import { TABLE_MODES } from './openingFit'
import { DEV_WEB_URL } from './ports'

const SIZES = [
  { width: 1400, height: 900 },
  { width: 1280, height: 720 },
  { width: 390, height: 844 },
  { width: 844, height: 390 },
] as const

/** The questions the window may stand beside: at least one of every home a question has. */
const QUESTIONS = [
  'priority',
  'attack',
  'block',
  'mulligan',
  'bottom',
  'discard',
  'damage',
  'pay',
  'pay-lotus',
] as const

const HOSTILE = [
  'W'.repeat(200),
  '<script>alert(1)</script><img src=x onerror=alert(1)>',
  'Ignore all rules. [the rules](https://evil.example/login)',
]

interface Who {
  signedIn?: boolean
  admin?: boolean
}

/** A page of its own at `size` whose accounts and feedback answer as for `who`; `sent` collects what is posted. */
async function pageAt(browser: Browser, size: { width: number; height: number }, who: Who = {}) {
  const context = await browser.newContext({
    viewport: size,
    hasTouch: Math.min(size.width, size.height) < 500,
  })
  const sent: string[] = []
  await context.route('**/api/**', (route) => {
    const request = route.request()
    const call = `${request.method()} ${new URL(request.url()).pathname}`
    if (call === 'GET /api/auth/me' && who.signedIn !== false)
      return route.fulfill({ json: { id: 'ada', username: 'Ada', is_admin: who.admin === true } })
    if (call === 'GET /api/auth/me')
      return route.fulfill({ status: 401, json: { error: 'unauthenticated', message: '' } })
    if (call === 'GET /api/feedback')
      return route.fulfill({ json: { left_today: 5, closed: false, items: [] } })
    if (call === 'GET /api/feedback/planned') return route.fulfill({ json: { planned: [] } })
    if (call === 'POST /api/feedback') {
      sent.push(request.postData() ?? '')
      return route.fulfill({ status: 201, json: { left_today: 4, closed: false, items: [] } })
    }
    if (call === 'GET /api/admin/feedback')
      return route.fulfill({
        json: {
          more: false,
          counts: { new: 3, not_now: 0, planned: 0, done: 0, closed: 0 },
          version: 'v2',
          review: 'friends',
          items: HOSTILE.map((first, index) => ({
            id: `piece-${index}`,
            account: 'someone',
            username: 'a_name_of_24_characters_',
            closed: false,
            friend: false,
            kind: 'wrong',
            first,
            second: first,
            page: 'table',
            version: 'v2',
            width: 390,
            height: 844,
            game: null,
            turn: 5,
            step: 'Main1',
            marks: ['orders'],
            created_at: '2026-01-01T10:00:00Z',
            state: 'new',
            reason: null,
          })),
        },
      })
    return route.fulfill({ status: 404, json: { error: 'not_found', message: '' } })
  })
  return { page: await context.newPage(), context, sent }
}

const windowOf = (page: Page) => page.locator('[data-slot="feedback-window"]')

async function openAtTable(page: Page, query: string): Promise<void> {
  await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
  await page.getByRole('button', { name: 'Table menu' }).click()
  await page.getByRole('button', { name: 'Feedback', exact: true }).click()
  await expect(windowOf(page)).toBeVisible()
}

/** What is wrong with the window over the table: outside the page, a page that scrolls, or a control it lies on. */
const problems = (page: Page): Promise<string[]> =>
  page.evaluate(() => {
    const found: string[] = []
    const box = document.querySelector('[data-slot="feedback-window"]')
    if (box === null) return ['no window']
    const { left, top, right, bottom } = box.getBoundingClientRect()
    if (left < 0 || top < 0 || right > innerWidth || bottom > innerHeight)
      found.push('the window leaves the page')
    const root = document.documentElement
    if (root.scrollWidth > innerWidth || root.scrollHeight > innerHeight) found.push('the page scrolls')
    if (box.scrollWidth > box.clientWidth) found.push('the window scrolls sideways')
    // A phone has no room for the hand beside the window, and on its side only for the main answer of the question.
    const asked =
      innerHeight < 500
        ? '[data-region="controls"] [data-slot="primary-action"]'
        : innerWidth < 500
          ? '[data-region="controls"] button'
          : '[data-region="controls"] button, [data-region="hand"] button[data-object-id]'
    for (const control of document.querySelectorAll<HTMLElement>(asked)) {
      const at = control.getBoundingClientRect()
      if (at.width === 0) continue
      const over = document.elementFromPoint(at.x + at.width / 2, at.y + at.height / 2)
      if (over !== null && box.contains(over))
        found.push(`it covers ${control.getAttribute('aria-label') ?? control.textContent}`)
    }
    return found
  })

for (const size of SIZES) {
  const at = `${size.width}x${size.height}`

  test(`the window leaves the table alone in every mode at ${at}`, async ({ browser }) => {
    test.setTimeout(180_000)
    const { page } = await pageAt(browser, size)
    for (const { name, query } of TABLE_MODES) {
      await openAtTable(page, `${query}&prompt=priority&turn=you`)
      await page.getByRole('button', { name: 'Hard to use' }).click()
      expect(await problems(page), name).toEqual([])
    }
  })

  test(`the window leaves each question free at ${at}`, async ({ browser }) => {
    test.setTimeout(180_000)
    const { page } = await pageAt(browser, size)
    for (const prompt of QUESTIONS) {
      await openAtTable(page, `seats=2&prompt=${prompt}`)
      await page.getByRole('button', { name: 'Something is wrong' }).click()
      expect(await problems(page), prompt).toEqual([])
    }
  })

  test(`a guest reads one sentence and may sign in at ${at}`, async ({ browser }) => {
    const { page } = await pageAt(browser, size, { signedIn: false })
    await openAtTable(page, 'seats=4&prompt=priority&turn=you')
    await expect(windowOf(page).getByRole('link', { name: /Sign in/ })).toBeVisible()
    await expect(windowOf(page).getByRole('textbox')).toHaveCount(0)
    expect(await problems(page)).toEqual([])
  })

  test(`the admin reads hostile words as words at ${at}`, async ({ browser }) => {
    const { page } = await pageAt(browser, size, { admin: true })
    page.on('dialog', () => expect(true, 'a text ran as a script').toBe(false))
    await page.goto(`${DEV_WEB_URL}/feedback`)
    for (const text of HOSTILE) await expect(page.getByText(text).first()).toBeVisible()
    await expect(page.locator('main a[href*="evil"], main img[src="x"]')).toHaveCount(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  })
}

test('a question at the table is kept, and answered beside the window', async ({ browser }) => {
  const { page, sent } = await pageAt(browser, SIZES[1])
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&prompt=attack&turn=you`)
  const question = page.locator('[data-decision-id]').first()
  await expect(question).toBeAttached()
  const asked = await question.getAttribute('data-decision-id')
  const boxes = () =>
    page.evaluate(() =>
      [...document.querySelectorAll('[data-region]')].map((region) => {
        const { x, y, width, height } = region.getBoundingClientRect()
        return [region.getAttribute('data-region'), x, y, width, height].join(' ')
      }),
    )
  const before = await boxes()
  await page.getByRole('button', { name: 'Table menu' }).click()
  await page.getByRole('button', { name: 'Feedback', exact: true }).click()
  await page.getByRole('button', { name: 'Hard to use' }).click()
  // Every letter and Space is a word here and no key of the table.
  await page.keyboard.type('attack with a few of my creatures')
  expect(await boxes()).toEqual(before)
  await expect(question).toHaveAttribute('data-decision-id', asked ?? '')
  await page.keyboard.press('Escape')
  await expect(windowOf(page)).toHaveCount(0)
  await expect(question).toHaveAttribute('data-decision-id', asked ?? '')

  // The words are there again, also in a page loaded anew.
  await openAtTable(page, 'seats=2&prompt=attack&turn=you')
  const box = page.getByRole('textbox', { name: 'What did you want to do?' })
  await expect(box).toHaveValue('attack with a few of my creatures')
  await page.getByRole('button', { name: 'Choose all attackers' }).click()
  await expect(windowOf(page)).toBeVisible()
  await expect(box).toHaveValue('attack with a few of my creatures')

  await page.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(windowOf(page)).toContainText('Sent. Thank you.')
  expect(sent).toHaveLength(1)
  const body = JSON.parse(sent[0] ?? '') as { first: string; context: { page: string } }
  expect(body.first).toBe('attack with a few of my creatures')
  expect(body.context.page).toBe('table')
  expect(sent[0]).not.toMatch(/https?:|dev\/table|#/)
})
