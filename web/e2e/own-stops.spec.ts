/**
 * Goal: with the stack stops level "My own only if I can respond", picked from the Stops panel by mouse, by touch and by
 * keyboard at the size of a laptop, a tablet and a phone, a seat's own spell resolves without a question where nothing it
 * holds is a response, and is asked over where something is; at the level a seat starts with it is asked in both. Needs
 * `E2E_DEAL=1`, which starts the dev table server.
 */
import { FlowPlayer, watchTable } from './flowPlayer'
import { DEAL, DEAL_DOOR_URL, DEAL_WEB_URL } from './ports'
import { openStops } from './stopsPanel'
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import type { Watched } from './flowPlayer'

const SIZES = [
  { name: 'laptop', by: 'mouse', viewport: { width: 1400, height: 900 }, hasTouch: false },
  { name: 'laptop', by: 'keyboard', viewport: { width: 1400, height: 900 }, hasTouch: false },
  { name: 'tablet', by: 'touch', viewport: { width: 820, height: 1180 }, hasTouch: true },
  { name: 'phone', by: 'touch', viewport: { width: 390, height: 844 }, hasTouch: true },
  { name: 'phone on its side', by: 'touch', viewport: { width: 844, height: 390 }, hasTouch: true },
] as const

const LEVEL = 'My own only if I can respond'

/** What is cast, and what else the hand holds. */
const HANDS = [
  { holds: 'a counterspell', rest: 'Counterspell', responds: true },
  { holds: 'a creature with flash', rest: 'Boon Satyr', responds: false },
]

test.skip(!DEAL, 'needs the dev table server (E2E_DEAL=1)')

/** Deals a table of two at which the first seat holds Harmonize and `rest`, with mana for both. */
async function deal(page: Page, rest: string): Promise<Watched> {
  const table = {
    seats: [
      { hand: ['Harmonize', rest], battlefield: ['Island*4', 'Forest*7'] },
      { by: 'passes', battlefield: ['Plains*3'] },
    ],
  }
  const dealt = await page.request.post(`${DEAL_DOOR_URL}/dev-table`, { data: table })
  expect(dealt.status(), await dealt.text()).toBe(200)
  const { game, seats } = (await dealt.json()) as { game: string; seats: { seat: number; token: string }[] }
  await page.addInitScript(() => localStorage.setItem('table-tour', 'seen'))
  const watched = watchTable(page)
  await page.goto(`${DEAL_WEB_URL}/game/${game}#seat=0&token=${seats[0]?.token ?? ''}`)
  await expect.poll(() => watched.asked?.kind).toBe('Priority')
  return watched
}

/** Picks the level from the Stops panel the way the player presses. */
async function pick(page: Page, by: 'mouse' | 'touch' | 'keyboard'): Promise<void> {
  await openStops(page)
  const button = page.locator('[data-slot="stack-stops"]')
  const level = page.getByRole('menuitemradio', { name: LEVEL })
  if (by === 'keyboard') {
    await button.focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('menuitemradio', { checked: true })).toBeVisible()
    for (let presses = 0; presses < 4; presses += 1) {
      if (await level.evaluate((line) => line === document.activeElement)) break
      await page.keyboard.press('ArrowDown')
    }
    await expect(level).toBeFocused()
    await page.keyboard.press('Enter')
  } else if (by === 'touch') {
    await button.tap()
    await level.tap()
  } else {
    await button.click()
    await level.click()
  }
  await openStops(page)
  await expect(button).toHaveAttribute('data-level', 'Answerable')
  await expect(button).toHaveAccessibleName(`Stack stops: ${LEVEL.charAt(0).toLowerCase()}${LEVEL.slice(1)}`)
  await page.keyboard.press('Escape')
}

/** Casts Harmonize and says whether the seat is asked while it is on the stack. */
async function askedOverMine(page: Page, watched: Watched, touch: boolean): Promise<boolean> {
  const player = new FlowPlayer(page, watched.seen, touch)
  const spell = [...watched.seen.objects.values()].find(({ name }) => name === 'Harmonize')
  if (spell === undefined) throw new Error('Harmonize is not in hand')
  const { asked } = watched
  await expect.poll(() => player.current()).toBe(String(asked?.id))
  await player.card(spell.id).first().waitFor()
  expect(await player.press(player.card(spell.id))).toBe(true)
  expect(await player.gone(asked?.id ?? 0)).toBe(true)
  for (;;) {
    await expect.poll(() => watched.asked?.kind).toBeDefined()
    const question = watched.asked
    if (question === null) continue
    if (question.kind === 'Priority') return watched.seen.stack > 0
    await player.answer(question)
  }
}

for (const { name, by, viewport, hasTouch } of SIZES) {
  test.describe(`${name}, ${by}`, () => {
    test.use({ viewport, hasTouch, isMobile: hasTouch })
    for (const { holds, rest, responds } of HANDS) {
      test(`holding ${holds}`, async ({ page }) => {
        const watched = await deal(page, rest)
        await pick(page, by)
        expect(await askedOverMine(page, watched, hasTouch)).toBe(responds)
        expect(watched.refused).toEqual([])
      })
    }
    test('as it is at first', async ({ page }) => {
      const watched = await deal(page, 'Boon Satyr')
      expect(await askedOverMine(page, watched, hasTouch)).toBe(true)
    })
  })
}
