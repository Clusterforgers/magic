// Goal: whose turn it is is painted at the table, not only written in class names: in each form of the table (a duel, a grid, tiles, two teams, a boss fight, a phone) exactly the seats that have the turn stand in a frame of the turn's colour with their name on a filled plate, the tile of one has its edge, a merged permanent's preview shows every card in it without a scroll, and nothing of a pod is wider or higher for it.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

// `/dev/table` is on the dev server alone.
test.use({ baseURL: DEV_WEB_URL })

/** What the page paints on the seats: the framed boards, the filled name plates and the edged tiles, by seat. */
async function painted(page: Page) {
  return page.evaluate(() => {
    const shown = (element: Element) => element.getClientRects().length > 0
    const all = (selector: string) => [...document.querySelectorAll<HTMLElement>(selector)].filter(shown)
    const clear = (color: string) => color === 'transparent' || /(,|\/) ?0\)$/.test(color)
    const frames = all('[data-seat-area]').filter((area) => {
      const style = getComputedStyle(area)
      return style.outlineStyle === 'solid' && style.outlineWidth === '3px' && !clear(style.outlineColor)
    })
    const plates = all('[data-slot="name-plate"]').filter(
      (plate) => !clear(getComputedStyle(plate).backgroundColor),
    )
    const edges = all('[data-seat-tile]').filter((tile) => {
      const inset = getComputedStyle(tile).boxShadow.match(/[^,]*\([^)]*\) 0px 0px 0px 3px inset/)
      return inset !== null && !clear(inset[0].replace(/ 0px 0px 0px 3px inset$/, ''))
    })
    const seat = (element: HTMLElement) =>
      Number(
        element.dataset.seatArea ??
          element.closest<HTMLElement>('[data-seat-tile]')?.dataset.seatTile ??
          element.closest<HTMLElement>('section[data-seat]')?.dataset.seat,
      )
    return {
      frames: frames.map(seat).sort(),
      plates: [...new Set(plates.map(seat))].sort(),
      edges: edges.map(seat).sort(),
    }
  })
}

const DESKTOP = { width: 1400, height: 900 }
const PHONE = { width: 390, height: 844 }

/** A form of the table, its size, the seats that have the turn and the tiles among them. */
const FORMS: [string, string, typeof DESKTOP, number[], number[]][] = [
  ['a duel', 'seats=2', DESKTOP, [1], []],
  ['a duel on your turn', 'seats=2&turn=you', DESKTOP, [0], []],
  ['four seats', 'seats=4', DESKTOP, [1], []],
  ['four seats on your turn', 'seats=4&turn=you', DESKTOP, [0], []],
  ['six seats with tiles', 'seats=6', DESKTOP, [1], [1]],
  ['two teams', 'teams=2hg', DESKTOP, [1, 3], []],
  ['a boss fight', 'boss=0&rework=2', DESKTOP, [3], []],
  ['a phone', 'seats=4', PHONE, [1], [1]],
  ['a phone on your turn', 'seats=4&turn=you', PHONE, [0], []],
]

for (const [name, query, viewport, turn, tiles] of FORMS) {
  test(`the seats that have the turn are marked at ${name}`, async ({ page }) => {
    await page.setViewportSize(viewport)
    await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
    await expect(page.locator('[data-seat-area]').first()).toBeVisible()
    await expect.poll(() => painted(page)).toEqual({ frames: turn, plates: turn, edges: tiles })
  })
}

test('a change of turn moves nothing of a pod', async ({ page }) => {
  // The pod whose turn begins swells for a moment; what counts is where its parts come to rest.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize(DESKTOP)
  const heads = async (query: string) => {
    await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
    await expect(page.locator('[data-seat-area]').first()).toBeVisible()
    return page.evaluate(() =>
      [...document.querySelectorAll('section[data-seat] h3, section[data-seat] [data-slot="seat-dot"]')]
        .map((element) => element.getBoundingClientRect())
        .flatMap(({ x, width }) => [x, width]),
    )
  }
  const yours = await heads('seats=4&turn=you')
  const theirs = await heads('seats=4')
  expect(yours).toHaveLength(theirs.length)
  // A name is drawn at a fraction of a pixel, so equal places may differ by less than one.
  expect(yours.filter((at, index) => Math.abs(at - (theirs[index] ?? 0)) >= 1)).toEqual([])
})

for (const [name, viewport] of [
  ['a desktop', DESKTOP],
  ['a low window', { width: 1280, height: 720 }],
] as const) {
  test(`a hover over a merged permanent shows every card in it without a scroll on ${name}`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport)
    await page.goto(`${DEV_WEB_URL}/dev/table?states=1`)
    await page.locator('[data-object-id]').filter({ hasText: 'Gemrazer' }).first().hover()
    const cards = page.getByTestId('card-preview').locator('[data-merged-card]')
    await expect(cards).toHaveCount(2)
    for (const card of await cards.all()) await expect(card).toBeInViewport({ ratio: 1 })
    await expect(cards.nth(1)).toContainText('Hill Giant')
  })
}
