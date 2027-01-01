// Goal: at a desk, on a phone and on a phone on its side a guest starts a quick game against bots with free new opening hands in one press more than without, is told that new hands are free and never a count, takes four, keeps seven cards, and opens another player's whole deck list in one press from that player's place; the next quick game remembers the switch.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import type { PreconListItem } from '../src/protocol/generated/PreconListItem'

const HANDS = 'Free new opening hands'

const COUNTS = {
  total: 100,
  verified: 100,
  read: 0,
  forge: 0,
  unverified: 0,
  partial: 0,
  manual: 0,
  stale: 0,
  unplayable: 0,
}

const PRECON: PreconListItem = {
  code: 'c1',
  name: 'Test Precon',
  set: 'c1',
  deck_type: 'Commander Deck',
  release_date: '2020-01-01',
  commanders: ['Test'],
  pictures: [],
  color_identity: [],
  card_count: 100,
  format: 'commander',
  state: 'verified',
  verified: true,
  playable: true,
  summary: {
    format: 'commander',
    state: 'verified',
    legal: true,
    issues: 0,
    to_read: 0,
    counts: COUNTS,
    zones: [],
  },
}

/**
 * The hermetic server has no precons to draw: the page is told of one, and its request goes to the server with the
 * built-in decks in their place. Everything else the page asks for, the house rules above all, reaches the server as sent.
 */
async function withBuiltInDecks(page: Page): Promise<{ rules: unknown[] }> {
  const asked: { rules: unknown[] } = { rules: [] }
  await page.route('**/api/precons', (route) =>
    route.fulfill({ json: { judging: false, precons: [PRECON] } }),
  )
  await page.route('**/api/games', async (route) => {
    if (route.request().method() !== 'POST') return route.fallback()
    const body = route.request().postDataJSON() as { house_rules?: unknown; seats: object[] }
    asked.rules.push(body.house_rules)
    const seats = body.seats.map((seat, at) => ({ ...seat, deck: at === 0 ? 'mono-green' : 'mono-red' }))
    return route.continue({ postData: JSON.stringify({ ...body, format: 'normal', seats }) })
  })
  return asked
}

for (const [size, viewport] of [
  ['a desk', { width: 1400, height: 900 }],
  ['a phone', { width: 390, height: 844 }],
  ['a phone on its side', { width: 844, height: 390 }],
] as const) {
  test(`a quick game with free new hands on ${size}`, async ({ browser }) => {
    const context = await browser.newContext({ viewport, hasTouch: viewport.width < 1000 })
    const page = await context.newPage()
    const errors: string[] = []
    page.on('pageerror', (error) => errors.push(error.message))
    const asked = await withBuiltInDecks(page)

    await page.goto('/')
    await page.getByRole('button', { name: 'Quick game', exact: true }).first().click()
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('textbox', { name: 'Your name' }).fill('Ada')
    const hands = dialog.getByRole('switch', { name: HANDS })
    await expect(hands).not.toBeChecked()
    await hands.click()
    await expect(hands).toBeChecked()
    await dialog.getByRole('button', { name: 'Start game' }).click()

    const question = page.locator('[data-slot="prompt-text"]').filter({ visible: true }).first()
    const hand = page.getByRole('list', { name: /Ada's hand/ }).first()
    // The opening hand is drawn large where there is room and as the usual hand elsewhere; both name their cards.
    const cards = (): Promise<string[]> =>
      hand
        .locator('button:is([data-object-id], [data-opening-card])')
        .evaluateAll((all: HTMLElement[]) =>
          all.map((card) => card.dataset['objectId'] ?? card.dataset['openingCard'] ?? '').sort(),
        )
    await expect(question).toContainText(/new hands? (is|are) free|free new hand/i)
    expect(asked.rules).toEqual([{ free_mulligans: 100 }])
    for (let taken = 0; taken <= 4; taken += 1) {
      if (taken > 0) {
        const before = await cards()
        await page.getByRole('button', { name: 'Mulligan', exact: true }).first().click()
        await expect.poll(cards, 'a new hand is drawn').not.toEqual(before)
      }
      await expect.poll(async () => (await cards()).length, 'a hand of seven').toBe(7)
      await expect(question).toContainText(/new hands? (is|are) free|free new hand/i)
      await expect(question).not.toContainText(/\b(100|9\d|bottom)\b/)
    }
    await page.getByRole('button', { name: 'Keep', exact: true }).first().click()
    // Nothing goes to the bottom: the next thing is the game, with the seven cards and at most the first draw.
    await expect(page.getByRole('button', { name: 'Mulligan', exact: true })).toHaveCount(0)
    await expect(question).not.toContainText(/bottom/i)
    expect(await hand.getByRole('listitem').count()).toBeGreaterThanOrEqual(7)

    // One press from another player's place at the table to their whole list.
    const lists = page.locator('button[data-list="whole"]:not([aria-label*="Ada"])').filter({ visible: true })
    await lists.first().click()
    const list = page.getByRole('dialog')
    await expect(list.getByText('60 cards, a public list.')).toBeVisible()
    await expect(list.locator('[data-slot="deck-line"]').first()).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(list).toHaveCount(0)

    await page.goto('/')
    await page
      .getByRole('button', { name: /choose another deck or opponents|^Quick game$/ })
      .first()
      .click()
    await expect(page.getByRole('dialog').getByRole('switch', { name: HANDS })).toBeChecked()
    expect(errors).toEqual([])
  })
}
