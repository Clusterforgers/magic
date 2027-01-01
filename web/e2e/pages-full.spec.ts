// Goal: the pages outside the table hold at 1920x1080, 1400x900, 1280x720, 820x1180 and 390x844 with as much in them as they get (forty-eight open games and four to continue under the longest names, three hundred games, eighty decks, every precon, a full lobby, a deck in the builder, a won game of four with awards and moments): nothing is cut off, no two controls overlap, the action one came for is in the window; and while the account's games, decks and cards to read arrive late, what already stands there does not move.
import type { Page } from '@playwright/test'
import { account, answerFrom } from '../bench/lib/account.mjs'
import { measure, settle, TEXT_FLOOR } from './layoutAudit'
import type { Ask } from './layoutAudit'
import { DEV_WEB_URL } from './ports'
import { expect, test } from './test'

const SIZES = [
  [1920, 1080],
  [1400, 900],
  [1280, 720],
  [820, 1180],
  [390, 844],
] as const

/** A player whose last quick game was a deck with the longest name against three bots, and who left games open. */
function remember(open: number): void {
  const deck = {
    id: 'precon:c21',
    name: 'Grandmother Ravi Sengupta’s Extremely Long Fifty-Turn Group Hug',
    format: 'commander',
  }
  window.localStorage.setItem('magic.quickPlay', '{"against":"bots","players":4,"level":"normal"}')
  window.localStorage.setItem('magic.quickPlay.deck', JSON.stringify(deck))
  window.localStorage.setItem('magic.guestName', 'Ada')
  window.localStorage.setItem('magic.openGames', String(open))
}

interface Full {
  name: string
  path: string
  /** From this width on the page fits the window. */
  fitsFrom: number
  actions: Record<string, string>
  exempt?: string[]
  /** Answers the account's requests, for a page that asks them. */
  signedIn?: true
  ready: string
}

const FULL: readonly Full[] = [
  {
    name: 'Play',
    path: '/dev/play?view=many&account=1',
    fitsFrom: 0,
    actions: { 'the last deck': '[data-slot="play-deck"] button', Continue: 'main [data-continue]' },
    ready: 'main [data-continue]',
  },
  {
    name: 'My games',
    path: '/dev/games?view=many',
    fitsFrom: 0,
    actions: { Continue: 'main [data-game] a' },
    ready: 'main [data-game]',
  },
  {
    name: 'Decks',
    path: '/dev/decks?view=many',
    fitsFrom: 640,
    actions: { 'Import deck': 'text:Import deck', Play: 'main [data-deck] button' },
    ready: 'main [data-deck]',
  },
  {
    name: 'Precons',
    path: '/dev/precons',
    fitsFrom: 640,
    actions: { Play: 'main [data-slot="play-deck"] button' },
    ready: 'main [data-slot="play-deck"]',
  },
  {
    name: 'a lobby of six with long names',
    path: '/dev/lobby?seats=6&names=long&invites=1',
    fitsFrom: Infinity,
    actions: { Ready: 'text:Ready', 'Copy invite link': 'text:Copy invite link' },
    ready: 'main [data-slot="lobby-status"]',
  },
  {
    name: 'the builder',
    path: '/dev/builder',
    fitsFrom: 640,
    actions: { Save: 'main [data-slot="save-bar"] button, main [data-slot="search-save"]' },
    ready: 'main [data-slot="save-bar"]',
  },
  {
    name: 'Settings',
    path: '/settings',
    fitsFrom: Infinity,
    actions: { 'Change password': 'main form button[type="submit"]' },
    signedIn: true,
    ready: 'main form',
  },
  {
    name: 'a new game',
    path: '/new',
    fitsFrom: Infinity,
    actions: { 'Create game': 'main form button[type="submit"]' },
    signedIn: true,
    ready: 'main form',
  },
  {
    name: 'the end of a game of four',
    path: '/dev/table?result=won&seats=4',
    fitsFrom: 0,
    actions: { 'Play again': '[data-slot="table-again"] button', 'Back to Play': 'main a[href="/"]' },
    // The chat's row shows the newest line in short, with an ellipsis; a press opens it whole.
    exempt: [
      '[aria-hidden="true"]:has(> [data-slot="win-piece"])',
      '[data-slot="end-moments"]',
      ':has(> [data-slot="chat-last"])',
    ],
    signedIn: true,
    ready: 'main ul[aria-label="Best moments of this game"]',
  },
]

/**
 * The controls and headings of the page that lie over one another, by name: what is in view of each, inside the boxes
 * that scroll it. What stands on a card's picture belongs there, and a sticky foot lies over what scrolls under it.
 */
function overlaps(): string[] {
  const styles = (one: Element) => getComputedStyle(one)
  const above = (one: Element): Element[] => {
    const found: Element[] = []
    for (let at = one.parentElement; at !== null; at = at.parentElement) found.push(at)
    return found
  }
  const shown = [...document.querySelectorAll('main :is(h1, h2, a, button, input, select)')]
    .filter(
      (one) =>
        one.closest('[inert], [aria-hidden="true"]') === null &&
        one.checkVisibility({ contentVisibilityAuto: true }),
    )
    .filter((one) => !(one.getAttribute('aria-label') ?? '').startsWith('Art of '))
    .map((one) => {
      const { left, top, right, bottom } = one.getBoundingClientRect()
      const box = { left, top, right, bottom }
      for (const clip of above(one).filter((at) => styles(at).overflowY !== 'visible')) {
        const edge = clip.getBoundingClientRect()
        box.top = Math.max(box.top, edge.top)
        box.bottom = Math.min(box.bottom, edge.bottom)
      }
      return { one, box, foot: above(one).find((at) => styles(at).position === 'sticky') }
    })
    .filter(({ box }) => box.right - box.left > 1 && box.bottom - box.top > 1)
  const name = (one: Element): string =>
    `${one.tagName.toLowerCase()} "${(one.getAttribute('aria-label') ?? one.textContent).slice(0, 40)}"`
  return shown.flatMap(({ one, box, foot }, at) =>
    shown.slice(at + 1).flatMap(({ one: other, box: next, foot: under }) => {
      if (one.contains(other) || other.contains(one) || foot !== under) return []
      const wide = Math.min(box.right, next.right) - Math.max(box.left, next.left)
      const high = Math.min(box.bottom, next.bottom) - Math.max(box.top, next.top)
      // Joined buttons share their one-pixel edge.
      return wide <= 1.5 || high <= 1.5 ? [] : [`${name(one)} over ${name(other)}`]
    }),
  )
}

for (const page of FULL) {
  for (const [width, height] of SIZES) {
    test(`${page.name}, very full, is whole at ${width}x${height}`, async ({ browser }) => {
      const context = await browser.newContext({ viewport: { width, height }, hasTouch: width < 900 })
      const tab = await context.newPage()
      if (page.signedIn === true) await answerFrom(tab, account())
      await tab.addInitScript(remember, 2)
      await tab.goto(`${DEV_WEB_URL}${page.path}`)
      await tab.locator(page.ready).first().waitFor()
      await tab.addStyleTag({ content: '[data-dev-tool] { display: none !important; }' })
      const fits = width >= page.fitsFrom
      const ask: Ask = {
        actions: page.actions,
        reveal: !fits,
        exempt: page.exempt ?? [],
        floor: TEXT_FLOOR,
      }
      expect(await settle(() => tab.evaluate(measure, ask), { fits })).toEqual([])
      expect(await tab.evaluate(overlaps)).toEqual([])
    })
  }
}

/** Where every heading and control of the page stands that `selector` names. */
const places = (page: Page, selector: string): Promise<string[]> =>
  page.locator(selector).evaluateAll((all) =>
    all.map((one) => {
      const { x, y, width, height } = one.getBoundingClientRect()
      return `${one.tagName} ${[x, y, width, height].map(Math.round).join(' ')}`
    }),
  )

const LATE = [
  {
    name: 'Play, as the games to continue and the cards to read arrive',
    path: '/',
    held: /\/api\/(me\/games|reads)/,
    before: 'main [data-slot="continue-places"]',
    after: 'main [data-continue]',
    still: 'main :is(h1, h2, [data-slot="play-deck"] button, form input, form button, article)',
  },
  {
    name: 'My games, as the list arrives',
    path: '/games',
    held: /\/api\/me\/games/,
    before: 'main h1',
    after: 'main [data-game]',
    still: 'main :is(h1, header a)',
  },
  {
    name: 'Precons, as the list arrives',
    path: '/precons',
    held: /\/api\/precons$/,
    before: 'main h1',
    after: 'main [data-slot="play-deck"]',
    still: 'main h1',
  },
  {
    name: 'Decks, as the list arrives',
    path: '/decks',
    held: /\/api\/decks$/,
    before: 'main h1',
    after: 'main [data-deck]',
    still: 'main :is(h1, [data-coach="decks.import"])',
  },
] as const

for (const late of LATE) {
  for (const [width, height] of SIZES) {
    test(`nothing moves on ${late.name}, at ${width}x${height}`, async ({ browser }) => {
      const context = await browser.newContext({ viewport: { width, height }, hasTouch: width < 900 })
      const page = await context.newPage()
      await answerFrom(page, account())
      let release = (): void => undefined
      const asked = new Promise<void>((resolve) => {
        release = resolve
      })
      await page.route(late.held, async (route) => {
        await asked
        await route.fallback()
      })
      await page.addInitScript(remember, 1)
      await page.goto(`${DEV_WEB_URL}${late.path}`)
      await page.locator(late.before).first().waitFor({ state: 'attached' })
      await page.evaluate(() => document.fonts.ready.then(() => undefined))
      // The open games and the skeleton, which waits 300 ms, are there before the rest is let through.
      await page.waitForTimeout(600)
      const before = await places(page, late.still)
      expect(before.length).toBeGreaterThan(0)
      release()
      await page.locator(late.after).first().waitFor()
      expect(await places(page, late.still)).toEqual(before)
    })
  }
}
