// Goal: whatever a player's pod has to say, a long name, a life of seven digits, six kinds of mana, five commanders' damage, effects, crowns, eighty cards in a graveyard, a full exile and all of it at once, it is said whole, cut with a sign or counted: nothing leaves the pod, lies on another part or is cut across, a pod fills its column and a card is a finger high on touch, in a duel, a grid, focus tiles, six seats, Two-Headed Giant and a boss fight at every size; and the log breaks a long name in its column.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'
import { seatFaults } from './seatAudit'

const CASES = [
  'name',
  'life3',
  'negative',
  'thousands',
  'mana',
  'counters',
  'damage',
  'tax',
  'effects',
  'emblem',
  'crowns',
  'uses',
  'eighty',
  'exile',
  'uses.exile.effects.damage',
  'out',
  'mulligan',
  'worst',
]

/** The cases of the tables whose pods have a form that another table shows with all of them. */
const FEWER = ['name', 'thousands', 'damage', 'effects', 'crowns', 'uses.exile', 'out', 'worst']

const TABLES = {
  'a duel': 'board=duel',
  'four seats': 'seats=4',
  'focus tiles': 'seats=4&mode=focus',
  'six seats': 'seats=6',
  'Two-Headed Giant': 'seats=4&teams=2hg',
  'a boss fight': 'boss=1',
} as const

const SIZES = [
  [1400, 900],
  [1920, 1080],
  [1280, 720],
  [820, 1180],
  [390, 844],
] as const

for (const [table, query] of Object.entries(TABLES)) {
  for (const [width, height] of SIZES) {
    test(`${table} at ${width}x${height} says every case whole`, async ({ browser }) => {
      test.setTimeout(120_000)
      const touch = width < 1000
      const context = await browser.newContext({
        viewport: { width, height },
        hasTouch: touch,
        isMobile: touch,
        reducedMotion: 'reduce',
      })
      const page = await context.newPage()
      const faults: string[] = []
      for (const name of query === TABLES['a duel'] ? CASES : FEWER) {
        await page.goto(`${DEV_WEB_URL}/dev/table?${query}&pod=${name === 'worst' ? '' : 'quiet.'}${name}`)
        await page.locator('[data-seat], [data-seat-tile]').first().waitFor({ state: 'attached' })
        let seen: string[] = []
        // The rows measure themselves and the board settles: a fault counts once it stays.
        await expect
          .poll(async () => (seen = await page.evaluate(seatFaults)).length, {
            timeout: 2500,
            intervals: [300, 400, 600],
          })
          .toBe(0)
          .catch(() => undefined)
        faults.push(...seen.map((fault) => `${name}: ${fault}`))
      }
      await context.close()
      expect(faults).toEqual([])
    })
  }
}

for (const [table, query, prompt] of [
  ['a duel', 'board=duel', 'attack'],
  ['four seats', 'seats=4&mode=focus', 'attack'],
  ['a boss fight', 'boss=1', 'attack'],
] as const) {
  test(`${table}: a press on a line or a pile of a pod that can be picked picks the player`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1400, height: 900 })
    for (const pod of ['empty', 'uses.exile']) {
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}&pod=quiet.${pod}&prompt=${prompt}`)
      await page.locator('section[data-seat][data-defender]').first().waitFor()
      const taken = () =>
        page.evaluate(() =>
          [
            ...document.querySelectorAll<HTMLElement>(
              'section[data-defender] :is([data-pile-card]:not([data-legal]), [data-slot="seat-corner"] [data-zone="exile"])',
            ),
          ]
            .filter((part) => part.offsetWidth > 0)
            .map((part) => {
              const box = part.getBoundingClientRect()
              const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
              const free = hit?.closest('button') === null && hit.closest('section[data-defender]') !== null
              return `${part.textContent?.trim() ?? ''}: ${free ? 'the player' : 'the pile'}`
            }),
        )
      await expect.poll(async () => (await taken()).length, { message: pod }).toBeGreaterThan(0)
      const middles = await page.evaluate(() =>
        [
          ...document.querySelectorAll<HTMLElement>('section[data-defender]:has([data-slot="seat-corner"])'),
        ].map((pod) => {
          const box = pod.getBoundingClientRect()
          const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
          return hit?.closest('button')?.outerHTML.slice(0, 80) ?? ''
        }),
      )
      expect(middles.join(''), `${pod}: the middle of a pod`).toBe('')
      expect(
        (await taken()).filter((part) => part.endsWith('the pile')),
        pod,
      ).toEqual([])
    }
  })
}

test('the log breaks a name without a space instead of scrolling sideways', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&pod=worst`)
  const line = page.locator('li[data-kind]', { hasText: 'WWWW' }).first()
  await line.waitFor({ state: 'attached' })
  const wider = await line.evaluate((one) => {
    const list = one.closest('ol')?.parentElement
    return list ? list.scrollWidth - list.clientWidth : Number.NaN
  })
  expect(wider).toBe(0)
})
