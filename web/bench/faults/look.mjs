/** One look at a page for everything a script can tell is wrong: the reach gate, the words, the targets, the console. */
import { reach } from '../../e2e/reachAudit.ts'
import { watch, wrongs } from './watch.mjs'

/** The cards of a table and what scrolls on purpose, as `e2e/reach.spec.ts` leaves them out. */
export const TABLE_CARDS = [
  '[data-battlefield-seat] [data-object-id]',
  '[data-region="hand"]',
  '[data-slot="card-face"]',
  '[data-slot="tile-strip"]',
]
const OVERLAYS = [
  '[role="dialog"]',
  '[role="menu"]',
  '[role="listbox"]',
  '[role="tooltip"]',
  '[data-slot="popover-content"]',
  '[data-base-ui-inert]',
  '[data-slot="dialog-overlay"]',
  '[data-slot="choice-host"]',
  '[data-slot="choice-overlay"]',
  '[data-slot="rail-panel"]',
  '[data-slot="side-overlay"]',
  '[data-slot="decision-sheet"]',
  '[aria-label="Card preview"]',
  '[aria-label="Card details"]',
  '[data-slot="coach-card"]',
  // The cards of a moment pass over the board and go by themselves.
  '[data-slot="moment-cards"]',
  '[data-slot="moment"]',
]
/** A phone's 44 px buttons in the 32 px bar of a table on its side reach over the edge of the window (`TopBar.tsx`). */
const MEANT = /^cut off: .* at -?\d+,-\d+ \d+x44, \d+ % in view, by section "Game table"/

/** Listens to a page: what its console and its requests say, and what moves in it. Without a `database` a server answers 503. */
export async function listen(page, note, { database = true } = {}) {
  await page.addInitScript(watch)
  page.on('pageerror', (error) =>
    note('thrown', error.stack?.split('\n').slice(0, 4).join(' ') ?? error.message),
  )
  page.on('console', (message) => {
    // A refused request is told by its answer, below, with its address.
    if (message.text().startsWith('Failed to load resource')) return
    // The browser's own words to a page that was reloaded before anybody pressed on it, or left before it was drawn.
    if (/AudioContext was not allowed|preloaded using link preload/.test(message.text())) return
    if (['error', 'warning'].includes(message.type()))
      note(`console ${message.type()}`, message.text().slice(0, 300))
  })
  page.on('requestfailed', (request) => {
    const why = request.failure()?.errorText
    // Leaving a page ends what it was still loading.
    if (why !== 'net::ERR_ABORTED') note('request failed', `${request.method()} ${request.url()} ${why}`)
  })
  page.on('response', (response) => {
    const { pathname } = new URL(response.url())
    // A database without card data has no pictures, and a visitor without an account is told so.
    const known =
      (!database && response.status() === 503) ||
      /^\/api\/(images|cards)\//.test(pathname) ||
      pathname === '/api/auth/me'
    if (response.status() >= 400 && !known)
      note('refused', `${response.status()} ${response.request().method()} ${response.url()}`)
  })
}

/** A row whose items may be wider than it scrolls to read them; a phone's chat lines make room for its emoji. */
const WIDE = '[data-slot="replay-moments"], [data-slot="chat-line"]'

/** Everything wrong with the page as it stands: `fits` for a table, which never scrolls. */
export async function look(page, { fits, exempt = fits ? [...TABLE_CARDS, WIDE] : [WIDE] }) {
  const once = async () => {
    const seen = await page.evaluate(reach, { exempt, scrolls: !fits, overlays: OVERLAYS })
    const found = [...seen.findings, ...(await page.evaluate(wrongs, { exempt }))]
    return found.filter((one) => !MEANT.test(one))
  }
  const first = await once()
  if (first.length === 0) return first
  // What a second look no longer finds was on its way: a window that opens, a card in flight.
  await page.waitForTimeout(450)
  const again = await once()
  return first.filter((one) => again.includes(one))
}

/** What the page noticed by itself since the last call. */
export const noticed = (page) => page.evaluate(() => window.__faults?.take() ?? [])
