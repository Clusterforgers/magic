// Goal: the layout gate. Every page that needs no account (Play, Create, a lobby, an invite link, sign-in, register, the game-over screen) and the development routes that stand for the pages that do (the table, a lobby, the builder, the precons, the cards to check; those of a deck on reads and one with drafts waiting are also screenshotted at 390x844 and 1440x900) keep the layout rules in Chromium at the six sizes of docs/ui-design.md (1920x1080, 1440x900, 1366x768, 1280x720, 1024x768, 390x844) and 1600x1000, 1400x900, 768x1024 and 360x740, down and back up, in the light and the dark theme: the page never scrolls sideways, no element is cut off sideways by the window or a box that clips it (one drawn as its children only clips nothing), no text is under 12 px, every primary action is in the window and not covered, and a page meant to fit the window never scrolls down. Under a prompt sheet every opponent's battlefield keeps a row in view at the short sizes. Decks, My games and the builder with a real deck need Postgres and are held by accounts.spec.ts.
import { expect, test } from './test'
import type { APIRequestContext, BrowserContext, Page } from '@playwright/test'
import { playToTheEnd, Run } from './driver'
import { measure, problemsOf, TABLE_EXEMPT, TEXT_FLOOR, THEMES } from './layoutAudit'
import type { Ask } from './layoutAudit'
import { expectTheme, holdsAtEverySize, screenshots, showPane, themedContext } from './layoutGate'
import type { Rules } from './layoutGate'
import { createAndJoin, everyoneReady } from './lobby'
import { DEV_WEB_URL, WEB_URL } from './ports'

/** A page of the gate and the way to it. */
interface Stop extends Rules {
  name: string
  /** Screenshots the page at a phone and a laptop size once it holds the rules (`SHOT_SIZES`). */
  shots?: true
  /** Opens the page in the context and waits until it is drawn. */
  open(page: Page, context: BrowserContext): Promise<void>
}

const unique = (prefix: string): string => `${prefix}${Math.random().toString(36).slice(2, 7)}`

/** Makes a game as a script would: the host's seat is held and the others are open, for a public or an invite game. */
async function makeGame(
  request: APIRequestContext,
  host: string,
  visibility: 'public' | 'invite',
  seats: number,
): Promise<{ game: string; code: string; seats: { seat: number; token: string }[] }> {
  const made = await request.post('/api/games', {
    headers: { origin: WEB_URL },
    data: {
      format: 'normal',
      visibility,
      held: 1,
      seats: Array.from({ length: seats }, (_, index) => ({
        name: index === 0 ? host : `Open seat ${index}`,
        deck: index % 2 === 0 ? 'mono-green' : 'mono-red',
      })),
    },
  })
  expect(made.ok()).toBe(true)
  return (await made.json()) as { game: string; code: string; seats: { seat: number; token: string }[] }
}

/** The create form, filled in by a person who gives a name and takes the rest as it is. */
async function createFromForm(page: Page, seats: number): Promise<void> {
  await page.goto('/new')
  await page.getByRole('radio', { name: /^Normal/ }).check()
  await expect(page.getByRole('heading', { name: 'Create a game' })).toBeVisible()
  await page.getByLabel('Seats').fill(String(seats))
  await page.getByLabel('Your name').fill(unique('Host'))
  await page.getByRole('button', { name: 'Create game' }).click()
  await expect(page.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
}

/** A server without a database says it has no accounts; the sign-in pages are shown for one that does but has nobody in. */
async function signedOut(context: BrowserContext): Promise<void> {
  await context.route('**/api/auth/me', (route) =>
    route.fulfill({
      status: 401,
      contentType: 'application/json',
      body: JSON.stringify({ error: 'unauthenticated', message: 'Sign in first.' }),
    }),
  )
}

/** Somebody is signed in: the pages of an account ask only who. */
async function signedIn(context: BrowserContext): Promise<void> {
  await context.route('**/api/auth/me', (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ id: 'layout', username: 'Wilhelmina', is_admin: false }),
    }),
  )
}

/** Folds the decision sheet over the hand where one is open, as its grab handle does. */
async function foldSheet(page: Page): Promise<void> {
  const handle = page.locator('[data-slot="sheet-grab"][aria-expanded="true"]')
  if (await handle.isVisible()) await handle.press('Enter')
}

/**
 * The development table at a moment of a game: the hand and your life are always in view, and so is `primary`. Where a
 * decision's detail stands in the sheet over the hand (no side column), the sheet covers them by design
 * (docs/ui-design.md, Decisions): they are judged with the sheet folded, and a stop with `sheet: 'open'` judges the open
 * sheet with the answers alone.
 */
function tableStop(
  name: string,
  query: string,
  primary: 'pass' | 'keep' | 'prompt' | null,
  sheet: 'folded' | 'open' = 'folded',
): Stop {
  const main = '[data-region="controls"] [data-slot="primary-action"]'
  return {
    name,
    fitsFrom: 0,
    actions: {
      ...(primary === 'pass' ? { 'pass button': main } : {}),
      ...(primary === 'keep' ? { Keep: '[data-decision="Mulligan"] button' } : {}),
      ...(primary === 'prompt' ? { 'prompt button': '[data-slot="prompt-actions"] button' } : {}),
      ...(sheet === 'open'
        ? {}
        : {
            // The first card of the front row lies over no other card and is in view where the line scrolls; under a
            // decision sheet, even folded, the way to it is the sheet's handle. The opening hand is judged where it is
            // drawn: in the centre overlay off a phone, in the hand dock on one.
            hand:
              primary === 'keep'
                ? '[data-slot="opening-hand"] [data-slot="opening-card"], :root:not(:has([data-slot="opening-hand"])) [data-region="hand"] [data-slot="hand-slot"]:not([data-back]) button[data-object-id]'
                : ':root:not(:has([data-slot="decision-sheet"])) [data-region="hand"] [data-slot="hand-slot"]:not([data-back]) button[data-object-id], [data-slot="sheet-grab"]',
            life: '[data-you] [data-slot="life"]',
          }),
    },
    ...(sheet === 'folded' ? { afterResize: foldSheet } : {}),
    exempt: TABLE_EXEMPT,
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
      await page.locator('[data-region="controls"]').waitFor()
      // The route's own Effects button is a tool for looking at the table, not part of it, so it is not judged.
      await page.addStyleTag({ content: '[data-dev-tool] { display: none !important; }' })
      // A panel scene opens its row once the table is up, in the rail's panel or the sheet where the side area is one.
      if (query.startsWith('panel=')) await page.locator('[data-slot="commands-panel"] [data-open]').waitFor()
    },
  }
}

/** Shows the Deck pane with Stats and the cards played by hand open; from 1440 px they sit in the rail, which has no disclosure to click. */
async function openHand(page: Page): Promise<void> {
  await showPane(page, 'Deck')
  await page
    .getByRole('region', { name: 'Deck', exact: true })
    .getByRole('tab', { name: /^Played by hand/ })
    .press('Enter')
}

const STOPS: readonly Stop[] = [
  {
    name: 'Play, with open games',
    fitsFrom: 0,
    actions: {
      'Create game': 'main a[href="/new"]',
      'Join with a code': '#join-code + button',
      'Join an open game': 'main button[aria-label^="Join "]',
    },
    async open(page, context) {
      await makeGame(context.request, unique('Ada'), 'public', 2)
      await makeGame(context.request, 'Bartholomew-the-Long-Name-32', 'public', 4)
      await makeGame(context.request, unique('Cy'), 'public', 6)
      await page.goto('/')
      await expect(page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
      await expect(page.getByRole('button', { name: /^Join .+ seats?$/ }).first()).toBeVisible()
    },
  },
  {
    name: 'Create a game',
    // The form scrolls where its fields pass the window (docs/ui-design.md holds only the table to the window); its
    // footer sticks to the window's bottom, so Create game is in view at every size without a scroll.
    fitsFrom: Infinity,
    pinned: true,
    actions: { 'Create game': 'main form button[type="submit"]' },
    async open(page) {
      await page.goto('/new')
      await expect(page.getByRole('heading', { name: 'Create a game' })).toBeVisible()
    },
  },
  {
    name: 'Create a game, with Advanced open',
    fitsFrom: Infinity,
    pinned: true,
    actions: { 'Create game': 'main form button[type="submit"]' },
    async open(page) {
      await page.goto('/new')
      await page.getByText('Advanced', { exact: true }).click()
      await expect(page.getByRole('checkbox', { name: 'Give every seat its own link' })).toBeVisible()
    },
  },
  {
    name: 'Create a game, with House rules open',
    fitsFrom: Infinity,
    pinned: true,
    actions: { 'Create game': 'main form button[type="submit"]' },
    async open(page) {
      await page.goto('/new')
      await page.locator('[data-slot="house-rules"] summary').click()
      await expect(page.getByLabel('Starting life')).toBeVisible()
    },
  },
  {
    name: 'A lobby of four seats, as its host',
    fitsFrom: Infinity,
    actions: { Ready: 'text:Ready', 'Close game': 'text:Close game' },
    async open(page) {
      await createFromForm(page, 4)
    },
  },
  {
    name: 'An invite link',
    fitsFrom: 0,
    actions: { 'Join game': 'text:Join game' },
    async open(page, context) {
      const { code } = await makeGame(context.request, unique('Host'), 'invite', 2)
      await page.goto(`/join/${code}`)
      await expect(page.getByRole('heading', { level: 1, name: 'Join a game' })).toBeVisible()
    },
  },
  {
    name: 'The invite to a delve',
    fitsFrom: 0,
    actions: { 'Join the party': 'text:Join the party', 'All delves': 'main a[href="/delves"]' },
    async open(page, context) {
      await signedIn(context)
      await page.goto('/delves/join/DRAGON7')
      await expect(page.getByRole('button', { name: 'Join the party' })).toBeVisible()
    },
  },
  {
    name: 'The invite to a delve whose code no party has',
    fitsFrom: 0,
    actions: { 'Join the party': 'text:Join the party' },
    async open(page, context) {
      await signedIn(context)
      await page.route('**/api/delves/join/**', (route) =>
        route.fulfill({
          status: 404,
          contentType: 'application/json',
          body: JSON.stringify({ error: 'not_found', message: 'No such delve.' }),
        }),
      )
      await page.goto(`/delves/join/${'W'.repeat(40)}`)
      await page.getByRole('button', { name: 'Join the party' }).click()
      await expect(page.getByText('No party has this code')).toBeVisible()
    },
  },
  {
    name: 'Sign in',
    fitsFrom: 0,
    actions: { 'Sign in': 'main form button[type="submit"]' },
    async open(page, context) {
      await signedOut(context)
      await page.goto('/login')
      await expect(page.getByRole('heading', { level: 1, name: 'Sign in' })).toBeVisible()
    },
  },
  {
    name: 'Register',
    fitsFrom: 0,
    actions: { 'Create account': 'main form button[type="submit"]' },
    async open(page, context) {
      await signedOut(context)
      await page.goto('/register')
      await expect(page.getByRole('button', { name: 'Create account' })).toBeVisible()
    },
  },
  tableStop('The table (dev), 4 seats, your priority', 'seats=4&prompt=priority&turn=you', 'pass'),
  tableStop('The table (dev), 2 seats, the opening hand', 'seats=2&prompt=mulligan', 'keep'),
  tableStop('The table (dev), the duel board, your priority', 'board=duel&prompt=priority&turn=you', 'pass'),
  tableStop(
    'The table (dev), the duel board, attachments',
    'board=duel&equip=1&prompt=priority&turn=you',
    'pass',
  ),
  tableStop(
    'The table (dev), the duel board, revealed cards and notes',
    'board=duel&reveal=1&prompt=priority&turn=you',
    'pass',
  ),
  tableStop('The table (dev), the duel board, Rooms', 'board=duel&prompt=priority-rooms&turn=you', 'pass'),
  tableStop(
    'The table (dev), 4 seats, revealed cards and notes',
    'seats=4&reveal=1&prompt=priority&turn=you',
    'pass',
  ),
  tableStop(
    'The table (dev), the duel board, counters on players',
    'board=duel&counters=1&prompt=priority&turn=you',
    'pass',
  ),
  tableStop(
    'The table (dev), 4 seats, counters on players',
    'seats=4&counters=1&prompt=priority&turn=you',
    'pass',
  ),
  tableStop(
    'The table (dev), 12 seats in focus mode, counters on players',
    'seats=12&counters=1&prompt=priority&turn=you',
    'pass',
  ),
  tableStop('The table (dev), the heavy board, declaring blockers', 'board=heavy&prompt=block', 'prompt'),
  tableStop('The table (dev), 4 seats, declaring attackers', 'seats=4&prompt=attack&turn=you', 'prompt'),
  tableStop('The table (dev), 4 seats, declaring blockers', 'seats=4&prompt=block', 'prompt'),
  tableStop(
    'The table (dev), 4 seats, returning a commander',
    'seats=4&prompt=commander-return&turn=you',
    'prompt',
  ),
  tableStop(
    'The table (dev), 4 seats, returning a commander, the decision sheet open',
    'seats=4&prompt=commander-return&turn=you',
    'prompt',
    'open',
  ),
  tableStop('The table (dev), 6 seats, paying a cost', 'seats=6&prompt=pay', null),
  tableStop(
    'The table (dev), 6 seats, paying a cost, the decision sheet open',
    'seats=6&prompt=pay',
    'prompt',
    'open',
  ),
  tableStop('The table (dev), 12 seats, in focus mode', 'seats=12&prompt=priority&turn=you', 'pass'),
  tableStop('The table (dev), the Commands panel after a look at the top', 'panel=top', 'pass'),
  tableStop('The table (dev), the Commands panel with a card picked', 'panel=card', 'pass'),
  ...(
    [
      ['lobby', 'Descend'],
      ['map', 'Vote for Shop'],
      ['relics', 'Take Ember Idol'],
      ['shop', 'Leave the shop'],
      ['campfire', 'Rest'],
      ['event', 'Turn back'],
    ] as const
  ).map(([state, button]) => ({
    name: `A delve (dev) in the ${state} state`,
    fitsFrom: Infinity,
    actions: { [button]: `text:${button}` },
    async open(page: Page) {
      await page.goto(`${DEV_WEB_URL}/dev/delve?state=${state}`)
      await expect(page.getByRole('button', { name: button, exact: true }).first()).toBeVisible()
    },
  })),
  {
    name: 'A lobby (dev) of six seats',
    fitsFrom: Infinity,
    actions: { Ready: 'text:Ready', 'Close game': 'text:Close game' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/lobby?seats=6&ready=1,2`)
      await expect(page.getByRole('button', { name: 'Ready', exact: true })).toBeVisible()
    },
  },
  {
    name: 'A lobby (dev) with the longest names',
    fitsFrom: Infinity,
    actions: { Ready: 'text:Ready', 'Close game': 'text:Close game' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/lobby?seats=4&names=long&visibility=invite`)
      await expect(page.getByRole('button', { name: 'Ready', exact: true })).toBeVisible()
    },
  },
  {
    name: 'A lobby (dev) of a Commander game with a long list of decks and a preview',
    fitsFrom: Infinity,
    actions: { Ready: 'text:Ready', 'Close game': 'text:Close game' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/lobby?seats=4&me=0&nodeck=0&account=1&format=commander&decks=many`)
      await expect(page.getByRole('option', { name: /Atraxa Superfriends/ })).toBeVisible()
      await expect(page.getByRole('button', { name: 'Ready', exact: true })).toBeVisible()
    },
  },
  {
    name: 'The deck builder (dev), the search pane',
    fitsFrom: 640,
    actions: { 'Search cards': 'main input[aria-label="Search cards"]' },
    afterResize: (page) => showPane(page, 'Search'),
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/builder`)
      await expect(page.getByRole('searchbox', { name: 'Search cards' })).toBeVisible()
    },
  },
  {
    name: 'The deck builder (dev), the deck pane',
    fitsFrom: 640,
    actions: { Save: 'text:Save' },
    afterResize: (page) => showPane(page, 'Deck'),
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/builder`)
      await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeAttached()
    },
  },
  {
    name: 'The deck builder (dev), on its Played by hand tab',
    fitsFrom: 640,
    actions: { Save: 'text:Save' },
    afterResize: openHand,
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/builder`)
      await openHand(page)
      await expect(page.getByRole('list', { name: 'Cards played by hand' })).toBeVisible()
    },
  },
  {
    name: 'The review screen (dev), a deck to read',
    fitsFrom: Infinity,
    actions: { 'Reads right': 'main [data-verdict="correct"]', 'Reads wrong': 'main [data-verdict="wrong"]' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/read`)
      await expect(page.locator('[data-slot="read-card"]')).toBeVisible()
    },
  },
  ...(['reads', 'drafts'] as const).map((deck): Stop => ({
    name: `The deck builder (dev), the deck pane of the deck ${deck === 'reads' ? 'on reads' : 'with drafts waiting'}`,
    fitsFrom: 640,
    actions: { Save: 'text:Save' },
    shots: true,
    afterResize: (page) => showPane(page, 'Deck'),
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/builder?deck=${deck}`)
      await expect(page.locator('[data-marker="read"]').first()).toBeAttached()
      if (deck === 'drafts')
        await expect(page.locator('[data-slot="check-to-read"]')).toHaveText(/2 cards to read/)
    },
  })),
  {
    name: 'A lobby (dev) of a Commander game with the deck with drafts waiting chosen',
    fitsFrom: Infinity,
    actions: { Ready: 'text:Ready', 'Close game': 'text:Close game' },
    shots: true,
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/lobby?seats=4&me=0&nodeck=0&account=1&format=commander`)
      await expect(page.getByRole('option', { name: /Omnath Landfall on Reads/ })).toBeVisible()
      await page.getByRole('option', { name: /Kenrith Drafts Waiting/ }).click()
      await expect(page.getByRole('option', { name: /Kenrith Drafts Waiting/ })).toHaveAttribute(
        'aria-selected',
        'true',
      )
      await expect(page.getByRole('button', { name: 'Ready', exact: true })).toBeVisible()
    },
  },
  {
    name: 'The precons (dev), one on reads and one with drafts waiting',
    fitsFrom: Infinity,
    actions: { 'cards to read': '[data-slot="to-read"]' },
    shots: true,
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/precons`)
      await expect(page.getByText('Exit from Exile').first()).toBeVisible()
      await expect(page.getByText('Tricky Terrain').first()).toBeVisible()
    },
  },
  {
    name: 'The cards to check (dev), drafts waiting beside a deck on reads',
    fitsFrom: Infinity,
    actions: { Review: 'text:Review 3 cards' },
    shots: true,
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/unvalidated?view=reads`)
      await expect(page.getByRole('link', { name: 'Review 3 cards' })).toBeVisible()
    },
  },
  {
    name: 'The review screen (dev), the dialog from the table',
    fitsFrom: Infinity,
    actions: { 'Reads right': '[data-slot="read-dialog"] [data-verdict="correct"]' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/read?view=dialog`)
      await expect(page.locator('[data-slot="read-dialog"] [data-slot="read-card"]')).toBeVisible()
    },
  },
  {
    name: 'The Accounts page (dev), thirty friends with long names',
    fitsFrom: Infinity,
    actions: { 'Make account': 'text:Make account' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/accounts?many=1&names=long`)
      await expect(page.getByRole('heading', { level: 1, name: 'Accounts' })).toBeVisible()
      await expect(page.getByText(`friend_29_`.padEnd(32, 'x'))).toBeVisible()
    },
  },
  {
    name: 'The Card support page (dev), a month of snapshots and a thousand missing cards',
    fitsFrom: Infinity,
    actions: { 'Search the missing cards': 'main input[type="search"]' },
    async open(page) {
      await page.goto(`${DEV_WEB_URL}/dev/support`)
      await expect(page.getByRole('heading', { level: 1, name: 'Card support' })).toBeVisible()
      await expect(page.locator('[data-slot="missing"]')).toBeVisible()
    },
  },
]

for (const theme of THEMES) {
  test.describe(`in the ${theme} theme`, () => {
    for (const stop of STOPS) {
      test(`${stop.name} keeps the layout rules at every size`, async ({ browser }, testInfo) => {
        const context = await themedContext(browser, theme)
        const errors: string[] = []
        try {
          const page = await context.newPage()
          page.on('pageerror', (error) => errors.push(error.message))
          await stop.open(page, context)
          await expectTheme(page, theme)
          await holdsAtEverySize(page, stop, `${stop.name} in the ${theme} theme`)
          if (stop.shots === true) await screenshots(page, stop, `${stop.name} ${theme}`, testInfo)
          expect(errors, 'uncaught exceptions').toEqual([])
        } finally {
          await context.close()
        }
      })
    }
  })
}

/** The least height of every opponent's battlefield a prompt sheet leaves in view on a short window: a row of their cards. */
const BOARD_IN_VIEW_PX = 60

test.describe('the opponents under a prompt sheet', () => {
  for (const prompt of ['targets', 'block-required', 'damage', 'pay']) {
    test(`keep a row of their battlefield in view at 1280x720 and the other short sizes: ${prompt}`, async ({
      page,
    }) => {
      for (const [width, height] of [
        [1280, 720],
        [1366, 768],
        [1024, 768],
      ] as const) {
        await page.setViewportSize({ width, height })
        await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=${prompt}`)
        await page.locator('[data-slot="prompt-actions"]').first().waitFor()
        await expect
          .poll(
            () =>
              page.evaluate(() => {
                const sheet = document.querySelector('[data-slot="shared-sheet"]')?.getBoundingClientRect()
                const zones = [
                  ...document.querySelectorAll('[data-area="opponents"] [data-slot="battlefield-zone"]'),
                ]
                if (sheet === undefined || zones.length === 0) return -1
                return Math.min(
                  ...zones.map((zone) => {
                    const box = zone.getBoundingClientRect()
                    return Math.min(box.bottom, sheet.top) - box.top
                  }),
                )
              }),
            { message: `the least opponent battlefield in view at ${width}x${height}` },
          )
          .toBeGreaterThanOrEqual(BOARD_IN_VIEW_PX)
      }
    })
  }
})

test.describe('the gate itself', () => {
  const ask = (actions: Record<string, string>, reveal = false): Ask => ({
    actions,
    reveal,
    exempt: [],
    floor: TEXT_FLOOR,
  })

  test('fails a phone page with a clipped button, a sideways scroll, small text and an action under a cover', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.setContent(`<!doctype html><html><body style="margin:0"><main>
      <div style="width:300px;overflow:hidden"><button style="margin-left:250px;width:120px">Clipped</button></div>
      <div style="display:contents;overflow-x:auto"><button style="width:200px">Drawn as its children</button></div>
      <div style="width:500px;height:10px"></div>
      <p style="font-size:9px">Tiny</p>
      <section data-battlefield-seat="1"><div data-slot="battlefield-zone" style="height:60px">
        <div data-lane="lands" style="width:100px;height:40px"></div>
        <div data-lane="creatures" style="width:100px;height:40px;margin-top:-20px"></div>
      </div></section>
      <button id="covered">Covered</button>
      <div style="position:fixed;inset:0"></div>
    </main></body></html>`)
    const look = await page.evaluate(measure, ask({ Covered: '#covered', Absent: '#absent' }))
    expect(problemsOf(look, { fits: true })).toEqual([
      'scrolls sideways 500 > 390',
      'cut off: button "Clipped" 250..370',
      'cut off: div 0..500',
      'small text: 9px "Tiny"',
      'lane: seat 1 lands over creatures',
      'Covered is covered',
      'Absent is missing',
    ])
  })

  test('fails a page that must fit when it scrolls down, and reaches an action below the fold when it may scroll', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await page.setContent(`<!doctype html><html><body style="margin:0"><main>
      <div style="height:1200px"></div><button id="below">Below</button>
    </main></body></html>`)
    const below = ask({ Below: '#below' })
    expect(problemsOf(await page.evaluate(measure, below), { fits: true })).toEqual([
      expect.stringMatching(/^scrolls down \d+ > 720$/),
      'Below is outside the window',
    ])
    const revealed = await page.evaluate(measure, { ...below, reveal: true })
    expect(problemsOf(revealed, { fits: false })).toEqual([])
    expect(await page.evaluate(() => window.scrollY), 'the scroll is put back').toBe(0)
  })
})

test('the game-over screen of a real game keeps the layout rules at every size in both themes', async ({
  browser,
}) => {
  test.setTimeout(5 * 60_000)
  const players = await createAndJoin(browser, [
    { name: 'Ada', deck: 'mono-green' },
    { name: 'Bo', deck: 'mono-red' },
  ])
  const run = new Run(2_500, 30_000)
  try {
    await everyoneReady(players)
    const [ada, bo] = players
    if (ada === undefined || bo === undefined) throw new Error('two players expected')
    await playToTheEnd(
      [
        { player: ada, style: { blocks: false, autoPay: false, yields: false } },
        { player: bo, style: { blocks: true, autoPay: true, yields: true } },
      ],
      run,
    )
    const rules: Rules = {
      fitsFrom: 0,
      actions: {
        'Play again': '[data-slot="table-again"] button',
        'Back to Play': 'main a[href="/"]',
      },
      // The winner's burst is decoration that flies past the window's edge from a phone's gutter.
      exempt: ['[aria-hidden="true"]:has(> [data-slot="win-piece"])'],
    }
    // The page follows the system's scheme while the choice is the system's, so the scheme is switched in place.
    for (const theme of THEMES) {
      for (const { name, page } of [ada, bo]) {
        await page.emulateMedia({ colorScheme: theme })
        await expectTheme(page, theme)
        await expect(page.locator('#over-title')).toBeVisible()
        await holdsAtEverySize(page, rules, `the game-over screen of ${name} in the ${theme} theme`)
      }
    }
    for (const player of players) expect(player.errors, `${player.name}'s page errors`).toEqual([])
  } finally {
    await Promise.all(players.map(({ context }) => context.close()))
  }
})
