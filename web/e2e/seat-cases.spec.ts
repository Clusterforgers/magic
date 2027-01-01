// Goal: whatever a player's pod has to say, a long name, a life of seven digits, six kinds of mana, five commanders' damage, effects, crowns, eighty cards in a graveyard, a full exile and all of it at once, it is said whole, cut with a sign or counted: nothing leaves the pod, lies on another part or is cut across, a pod fills its column and a card is a finger high on touch, in a duel, a grid, focus tiles, six seats, Two-Headed Giant and a boss fight at every size, a boss fight also in a window as low as a phone on its side; and the log breaks a long name in its column.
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
  'poison',
  'lastcards',
  'uses',
  'goals',
  'eighty',
  'exile',
  'uses.exile.effects.damage',
  'out',
  'mulligan',
  'bank',
  'clock',
  'life3.clock',
  'worst',
]

/** The cases of the tables whose pods have a form that another table shows with all of them. */
const FEWER = [
  'name',
  'thousands',
  'damage',
  'effects',
  'crowns',
  'uses.exile',
  'poison.lastcards',
  'out',
  'clock',
  'worst',
]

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

/** A window too low for the pods of a boss fight at their own height: a phone on its side, a small window. */
const LOW = [
  [844, 390],
  [1024, 500],
] as const

for (const [table, query] of Object.entries(TABLES)) {
  for (const [width, height] of query === TABLES['a boss fight'] ? [...SIZES, ...LOW] : SIZES) {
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

test('a tile near its end by one thing says the hand too, and by two says both', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const parts = async (pod: string): Promise<string[]> => {
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&mode=focus&pod=quiet.${pod}`)
    const row = page.locator('[data-tile-seat] [data-slot="tile-figures"]').first()
    await row.waitFor()
    await expect(row).toHaveAttribute('data-more')
    return row.evaluate((one) =>
      [...one.querySelectorAll<HTMLElement>('[data-level], [data-zone="hand"]')]
        .filter((chip) => chip.offsetWidth > 0)
        .map((chip) => chip.dataset['slot'] ?? chip.dataset['zone'] ?? ''),
    )
  }
  expect(await parts('damage')).toEqual(expect.arrayContaining(['commander-damage']))
  expect(await parts('poison.damage')).toEqual(expect.arrayContaining(['commander-damage', 'player-counter']))
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&mode=focus&pod=quiet.poison`)
  await expect(page.locator('[data-tile-seat]').first()).toContainText('9/10')
  await expect(page.locator('[data-tile-seat] [data-zone="hand"]').first()).toBeVisible()
})

test('a low pod in focus says both ways to lose and names a card to use again', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&mode=focus&pod=quiet.uses.poison.damage`)
  const pod = page.locator('[data-variant="panel"][data-seat="1"]')
  await expect(pod.locator('[data-slot="commander-damage"]').first()).toBeVisible()
  await expect(pod.locator('[data-slot="player-counter"]').first()).toBeVisible()
  await expect(pod.locator('[data-slot="pile-names"]')).toContainText('Reassembling Skeleton')
  // Its foot is in the pod: nothing is cut.
  const [foot, line] = await Promise.all(
    [pod, pod.locator('[data-slot="pile-names"]')].map((one) => one.boundingBox()),
  )
  expect((line?.y ?? 0) + (line?.height ?? 0)).toBeLessThanOrEqual((foot?.y ?? 0) + (foot?.height ?? 0))
})

test('the mana of a tile is called open', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&mode=focus&pod=quiet.poison`)
  await expect(page.locator('[data-tile-seat="2"] [data-slot="mana-total"]')).toHaveText(/^\d+open$/)
})

for (const [width, height] of [
  [390, 844],
  [390, 600],
  [360, 568],
] as const) {
  test(`every chip of your pod is 44 px to a finger at ${width}x${height}`, async ({ browser }) => {
    const context = await browser.newContext({
      viewport: { width, height },
      hasTouch: true,
      isMobile: true,
      reducedMotion: 'reduce',
    })
    const page = await context.newPage()
    for (const pod of ['uses', 'damage', 'exile.effects', 'poison.lastcards']) {
      await page.goto(`${DEV_WEB_URL}/dev/table?board=duel&pod=quiet.${pod}`)
      await page.locator('section[data-you] [data-slot="pod-chips"]').first().waitFor()
      const low = () =>
        page.evaluate(() =>
          [...document.querySelectorAll<HTMLElement>('section[data-you] button:enabled')]
            .filter((chip) => chip.offsetWidth > 0)
            .flatMap((chip) => {
              const box = chip.getBoundingClientRect()
              const [x, y] = [box.left + box.width / 2, box.top + box.height / 2]
              const answers = (dy: number) => chip.contains(document.elementFromPoint(x, y + dy))
              let [up, down] = [0, 0]
              while (up < 60 && answers(-up - 1)) up += 1
              while (down < 60 && answers(down + 1)) down += 1
              const high = up + down + 1
              return high < 43 ? [`${chip.ariaLabel ?? chip.textContent}: ${high} px`] : []
            }),
        )
      await expect.poll(low, { message: pod }).toEqual([])
    }
    await context.close()
  })
}

for (const [width, height] of [
  [1400, 900],
  [1280, 720],
] as const) {
  test(`a press on a chip of a pod picks its seat while a defender is chosen, at ${width}x${height}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&boss=1&prompt=attack&turn=you&step=declareattackers`)
    await page
      .getByRole('button', { name: /Choose all attackers/ })
      .first()
      .waitFor()
    const pod = page.locator('section[data-seat="2"][data-defender]')
    const chip = pod.locator('[data-slot="commander-damage"]').first()
    await chip.waitFor()
    const box = await chip.boundingBox()
    if (box === null) throw new Error('the pod shows its commander damage')
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
    await expect(pod).toHaveAttribute('data-defender', 'chosen')
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })
}
