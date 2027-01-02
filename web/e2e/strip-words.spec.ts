// Goal: no word at the table is a scrap and no button too small: the buttons that order triggers are 24 px high, on a phone on its side the strip names everybody who still decides on a hand and the whole name of the top of the stack, what the top of the stack aims at shows a start one can read or gives way whole, at every width of the strip, on a desk the wait that goes round the table moves no chip of the stack, and the band that asks to pick a card for a command takes the width of its words on a phone, in light and dark, and names no key to a finger.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const SIDEWAYS = { width: 844, height: 390 }

/** How much of its words `line` cuts, in px. */
const cutOf = (line: Element): number =>
  Math.max(line.scrollWidth - line.clientWidth, line.scrollHeight - line.clientHeight)

for (const seats of [2, 3, 4])
  for (const names of ['', '&names=long'])
    for (const prompt of ['mulligan', 'bottom'])
      test(`on a phone on its side the strip says the whole opening: ${seats} seats, ${prompt}${names}`, async ({
        page,
      }) => {
        await page.setViewportSize(SIDEWAYS)
        await page.goto(`${DEV_WEB_URL}/dev/table?seats=${seats}&prompt=${prompt}&bare=1${names}`)
        const line = page.locator('[data-region="shared"] [data-slot="opening-line"]')
        await expect(line).toBeInViewport({ ratio: 1 })
        await expect.poll(() => line.evaluate(cutOf)).toBeLessThanOrEqual(1)
        const strip = await page.locator('[data-slot="shared-sheet"]').boundingBox()
        const box = await line.boundingBox()
        const dock = await page.locator('[data-region="controls"] [data-slot="dock-body"]').boundingBox()
        if (strip === null || box === null || dock === null) throw new Error('no strip, line or dock')
        expect(box.y).toBeGreaterThanOrEqual(strip.y)
        expect(box.y + box.height).toBeLessThanOrEqual(strip.y + strip.height)
        if (dock.y < box.y + box.height) expect(box.x + box.width).toBeLessThanOrEqual(dock.x)
      })

for (const [what, query] of [
  ['a spell over others', 'seats=4&prompt=priority&turn=you'],
  ['a spell aimed at a card', 'seats=4&prompt=priority&turn=you&far=1'],
  ['a long stack', 'seats=4&crowd=1'],
  ['a table that waits', 'seats=4'],
  ['two seats', 'seats=2&prompt=priority&turn=you'],
] as const)
  test(`on a phone on its side the top of the stack has its whole name, ${what}`, async ({ page }) => {
    await page.setViewportSize(SIDEWAYS)
    await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
    const top = page.locator('[data-slot="stack-chips"] [data-stack-chip]').first()
    await expect(top).toBeInViewport()
    await page.waitForTimeout(700)
    for (const name of ['Lightning Bolt', 'Krenko, Mob Boss', 'Svyelun of Sea and Sky']) {
      const cut = await top.evaluate(async (chip, text) => {
        const words = chip.querySelector(':scope > .truncate:not([data-slot])')
        if (words === null) throw new Error('no name on the chip')
        words.textContent = text
        // What it aims at gives way first.
        const aims = chip.querySelector('[data-slot="chip-targets"]')?.lastElementChild
        if (aims !== null && aims !== undefined) aims.textContent = "→ Bartholomew Longfellow 3's Serra Angel"
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        return words.scrollWidth - words.clientWidth
      }, name)
      expect.soft(cut, name).toBeLessThanOrEqual(1)
    }
  })

const TABLES = {
  'four seats': 'seats=4&prompt=priority&turn=you&fx=activate',
  'six seats': 'seats=6&prompt=priority&turn=you&fx=activate',
  'a boss fight': 'boss=1&prompt=priority&turn=you&fx=activate',
} as const

for (const [name, query] of Object.entries(TABLES))
  for (const theme of ['light', 'dark'] as const)
    test(`the top of the stack aims in whole words or none, ${name}, ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme })
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
      const aims = page.locator('[data-slot="chip-targets"]').first()
      // The scene opens, then an ability is activated.
      await expect(aims).toBeAttached({ timeout: 20_000 })
      for (const width of [1400, 1180, 1024, 900, 844, 780, 740, 700, 660, 620])
        for (const words of ['→ Serra Angel', '→ Svyelun of Sea and Sky, Bo']) {
          await page.setViewportSize({ width, height: width > 900 ? 800 : 390 })
          await page.waitForTimeout(150)
          const seen = await aims.evaluate((one, text) => {
            const inner = one.lastElementChild ?? one
            const before = inner.textContent
            inner.textContent = text
            const box = one.getBoundingClientRect()
            const line = inner.getBoundingClientRect()
            const drawn = line.top < box.bottom - 2 ? Math.min(line.right, box.right) - line.left : 0
            inner.textContent = before
            return Math.round(drawn)
          }, words)
          if (seen > 0) expect(seen, `"${words}" at ${width} px`).toBeGreaterThanOrEqual(47)
        }
    })

test('the buttons that order triggers take a press of 24 by 24 px and leave the rows as high as their words', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1400, height: 900 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&prompt=order`)
  const buttons = page.locator('[data-slot="trigger-row"] [data-move]')
  await expect(buttons.first()).toBeVisible()
  const boxes = await buttons.evaluateAll((all) =>
    all.map((one) => {
      const { width, height, top, bottom } = one.getBoundingClientRect()
      const row = one.closest('li')?.getBoundingClientRect()
      // The place, the picture, the words, the buttons.
      const words = one.closest('li')?.children[2]?.getBoundingClientRect().height ?? 0
      return {
        width,
        height,
        top,
        bottom,
        words,
        row: row?.height ?? 0,
        from: row?.top ?? 0,
        to: row?.bottom ?? 0,
      }
    }),
  )
  expect(boxes.length).toBeGreaterThanOrEqual(4)
  for (const [at, box] of boxes.entries()) {
    expect(box.width).toBeGreaterThanOrEqual(24)
    expect(box.height).toBeGreaterThanOrEqual(24)
    expect(box.top).toBeGreaterThanOrEqual(box.from)
    expect(box.bottom).toBeLessThanOrEqual(box.to)
    // As high as its words or as the two buttons of before, with the row's own 15 px.
    expect(box.row).toBeLessThanOrEqual(Math.max(box.words, 46) + 16)
    if (at % 2 === 1) expect(box.top).toBeGreaterThanOrEqual((boxes[at - 1]?.bottom ?? 0) - 0.5)
  }
})

for (const theme of ['light', 'dark'] as const)
  test(`the band that asks for a card stands on one line of a phone, ${theme}`, async ({ browser }) => {
    const context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      isMobile: true,
      colorScheme: theme,
    })
    const page = await context.newPage()
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=priority&turn=you`)
    await page.getByRole('button', { name: /^Commands, log, chat and stack/ }).click()
    await page.getByRole('tab', { name: /^Commands/ }).click()
    await page.locator('[data-command="pick"]').click()
    const band = page.locator('[data-slot="pick-banner"]')
    await expect(band).toBeInViewport({ ratio: 1 })
    expect((await band.boundingBox())?.height ?? 999).toBeLessThanOrEqual(56)
    await expect(band.getByText('Escape cancels.')).toBeHidden()
    await context.close()
  })

for (const [width, height] of [
  [844, 390],
  [390, 844],
] as const)
  test(`the reason that nothing can be played stands whole on its line at ${width}x${height}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=priority&turn=you`)
    const line = page
      .locator('[data-region="controls"] .prompt-sentence-clamp, .decision-home .prompt-sentence-clamp')
      .first()
    await expect(line).toBeVisible()
    for (const words of ['No play: too little mana.', 'No play: land played, too little mana.']) {
      const cut = await line.evaluate((one, text) => {
        one.textContent = text
        return one.scrollHeight - one.clientHeight
      }, words)
      expect(cut, words).toBeLessThanOrEqual(1)
    }
  })

test('on a desk the top of a short stack has its whole name beside the status', async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&prompt=order`)
  const top = page.locator('[data-slot="stack-chips"] [data-stack-chip]').first()
  await expect(top).toBeInViewport()
  await page.waitForTimeout(700)
  const cut = await top.locator(':scope > .truncate:not([data-slot])').evaluate(cutOf)
  expect(cut).toBeLessThanOrEqual(1)
})

for (const names of ['', '&names=long'])
  test(`over a stack the wait goes round the table without moving a chip on a desk${names}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1400, height: 900 })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&crowd=1${names}`)
    const line = page.locator('[data-slot="waiting-line"]')
    await expect(line).toBeAttached()
    // The scene passes for the viewer, whose note hides the line: as while another seat decides, there is none.
    await page
      .locator('[data-slot="nothing-to-do"]')
      .evaluateAll((notes) => notes.forEach((note) => note.setAttribute('data-slot', 'gone')))
    await expect(line).toBeVisible()
    // The chips slide in as the scene opens.
    await page.waitForTimeout(700)
    const places = () =>
      page
        .locator('[data-slot="strip-stack"] button, [data-slot="strip-status"]')
        .evaluateAll((parts) => parts.map((part) => Math.round(part.getBoundingClientRect().x)))
    const seen = new Set<string>()
    for (const [name, news] of [
      ['Bo', ''],
      ['Cyra', 'Cyra draws 2 cards'],
      ['Dov', ''],
      ['Bartho', 'Bo casts Opt'],
    ] as const) {
      await line.evaluate((element, who) => {
        element.textContent = `Waiting for ${who} to act or pass`
      }, name)
      // What the last batch did is said beside it, and is gone again.
      await page.locator('[data-slot="strip-row"] > :last-child').evaluate((element, words) => {
        element.textContent = words
      }, news)
      await page.waitForTimeout(250)
      seen.add(JSON.stringify(await places()))
    }
    expect([...seen]).toHaveLength(1)
  })
