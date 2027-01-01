// Goal: on the development table (a duel, a grid of six, two teams, Two-Headed Giant and the boss) every decision kind has one home, the strip between the boards stays one status line and no board, card, hand or column moves from one prompt to the next: a card's question stands under its card in the Stack panel with the column open, in the dock with it folded or on its Log tab, and in the bar on a phone, whose payment grows into a sheet of at most 330 px; the answers are in the window and uncovered (your cards size anew, in place, only where the dock grows over their corner), and the dock and the bar never scroll. The dock above the pass controls never scrolls for a request to the table or its switches, also under a finger, where its buttons and switch lines are 44 px high. The word a card on the board wears while it asks stands clear of its power and toughness at every width of the cards.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

type Box = [number, number, number, number]

/** What a prompt shows, read in one step. */
interface Shown {
  /** The strip's box. */
  strip: Box | null
  /** The homes drawn for the decision, by `data-home`. */
  homes: string[]
  /** The answers of the home outside the window or covered by something else. */
  hidden: string[]
  /** The dock or bar holds more than its box. */
  homeScrolls: boolean
  /** The boxes that must not move: the board rows, the first card of each, the hand and the side column. */
  still: Record<string, Box | null>
  /** The centre overlay or a window lays out a choice: the strip stands above the hand meanwhile. */
  overlay: boolean
  /** The dock's body grows above its cell, over the corner of your board. */
  dockOver: boolean
  /** A phone's payment sheet. */
  sheet: Box | null
}

function readShown(): Shown {
  const box = (element: Element | null): Box | null => {
    if (element === null) return null
    const { x, y, width, height } = element.getBoundingClientRect()
    return [Math.round(x), Math.round(y), Math.round(width), Math.round(height)]
  }
  const one = (selector: string): Box | null => box(document.querySelector(selector))
  const lines = [...document.querySelectorAll<HTMLElement>('[data-slot="decision-line"]')]
  const hidden: string[] = []
  // A payment's answers stand in the dock under every home of its question.
  for (const line of [...lines, ...document.querySelectorAll<HTMLElement>('[data-slot="dock-answers"]')]) {
    for (const answer of line.querySelectorAll<HTMLElement>('[data-slot="prompt-actions"] > button')) {
      const at = answer.getBoundingClientRect()
      const name = answer.getAttribute('aria-label') ?? answer.textContent ?? ''
      // A disabled button takes no pointer, so the point finds what is under it; it is in view all the same.
      if (at.width === 0 || answer.matches(':disabled')) continue
      if (
        at.top < 0 ||
        at.bottom > window.innerHeight + 0.5 ||
        at.left < 0 ||
        at.right > window.innerWidth + 0.5
      ) {
        hidden.push(`${name} is outside the window`)
        continue
      }
      const top = document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2)
      if (top === null || !answer.contains(top)) hidden.push(`${name} is covered`)
    }
  }
  const home = document.querySelector<HTMLElement>('[data-slot="decision-dock"], [data-slot="decision-bar"]')
  return {
    strip: one('[data-region="shared"]'),
    homes: lines.map((line) => line.dataset['home'] ?? 'none'),
    hidden,
    homeScrolls: home !== null && home.scrollHeight > home.clientHeight + 1,
    still: {
      opponents: one('[data-area="opponents"]'),
      own: one('[data-area="own"]'),
      hand: one('[data-area="hand"]'),
      controls: one('[data-area="controls"]'),
      side: one('aside[data-side]'),
      'own card': one('[data-area="own"] button[data-object-id][data-size]'),
      'their card': one('[data-area="opponents"] button[data-object-id][data-size]'),
    },
    overlay: document.querySelector('[data-slot="choice-host"]:not([hidden])') !== null,
    dockOver:
      (document.querySelector('[data-slot="dock-body"]')?.getBoundingClientRect().top ?? Infinity) <
      (document.querySelector('[data-region="controls"]')?.getBoundingClientRect().top ?? -Infinity) - 1,
    sheet: one('[data-slot="decision-sheet"]'),
  }
}

/** The decisions of one moment of the fixture game, a kind each; `null` is the table between decisions. */
const PROMPTS = [
  null,
  'yesno',
  'option',
  'mode-two',
  'targets',
  'cards-graveyard',
  'order',
  'pay',
  'x',
  'x-wide',
  'scry',
  'order-cards',
  'divide',
  'targets-shares',
  'mana-mix',
  'each-card',
  'costs',
  'replacement',
] as const

/** The game's questions, answered in the dock whatever the column shows. */
const GAME_ASKS = new Set(['priority', 'attack', 'block', 'mulligan', 'discard', 'bottom'])

type Side = 'open' | 'folded' | 'log'

/** The home a decision of `prompt` has on a desktop with the side column `side`. */
const homeOf = (prompt: string, side: Side): string =>
  GAME_ASKS.has(prompt) || side !== 'open' ? 'dock' : 'panel'

/** Opens the dev table's `prompt` on `table` with the side column as asked, and reads it once it has settled. */
async function show(page: Page, table: string, prompt: string | null, side: Side = 'open'): Promise<Shown> {
  await page.goto(
    `${DEV_WEB_URL}/dev/table?${table}&side=${side}${prompt === null ? '' : `&prompt=${prompt}`}`,
  )
  await page.locator('[data-slot="shared-sheet"]').waitFor()
  if (prompt !== null)
    await page.locator('[data-slot="decision-line"]').first().waitFor({ state: 'attached' })
  // The boards fit themselves over a few frames: two equal reads in a row are the settled table.
  let last = ''
  await expect
    .poll(
      async () => {
        const now = JSON.stringify(await page.evaluate(readShown))
        const same = now === last
        last = now
        return same
      },
      { message: `${table} ${prompt ?? 'no prompt'} settles`, intervals: [150] },
    )
    .toBe(true)
  return page.evaluate(readShown)
}

/** Whether two boxes are the same to the pixel but one. */
const same = (a: Box | null, b: Box | null): boolean =>
  a === null || b === null ? a === b : a.every((value, at) => Math.abs(value - (b[at] ?? 0)) <= 1)

const TABLES = [
  'seats=2&board=duel',
  'seats=6&mode=grid',
  'seats=4&teams=2v2',
  'seats=4&teams=2hg',
  'seats=4&boss=1',
] as const

/** The column open on every table; folded and on its Log tab on the duel, which holds every home the others do. */
const RUNS: Array<[string, Side]> = [
  ...TABLES.map((table): [string, Side] => [table, 'open']),
  ['seats=2&board=duel', 'folded'],
  ['seats=2&board=duel', 'log'],
]

test.describe('the decision homes', () => {
  // Each test opens the table once for every decision kind.
  test.describe.configure({ timeout: 300_000 })

  for (const [width, height] of [
    [1400, 900],
    [1280, 720],
  ] as const) {
    for (const [table, side] of RUNS) {
      test(`one home and nothing moves on ${table}, column ${side}, at ${width}x${height}`, async ({
        page,
      }) => {
        await page.setViewportSize({ width, height })
        const quiet = await show(page, table, null, side)
        expect(quiet.strip?.[3], 'one line').toBe(36)
        for (const prompt of PROMPTS.slice(1) as string[]) {
          const shown = await show(page, table, prompt, side)
          const label = `${table} ${prompt} ${side} ${width}x${height}`
          expect(shown.homes, `${label}: one home`).toEqual([homeOf(prompt, side)])
          expect(shown.hidden, `${label}: answers in view`).toEqual([])
          expect(shown.homeScrolls, `${label}: the dock scrolls`).toBe(false)
          expect(shown.sheet, `${label}: no sheet off a phone`).toBeNull()
          if (shown.overlay) continue
          expect(same(shown.strip, quiet.strip), `${label}: the strip moved, ${shown.strip}`).toBe(true)
          for (const [name, box] of Object.entries(shown.still)) {
            // A payment opens your piles of equal lands, so each can be tapped: the cards of a full board size anew.
            if (prompt === 'pay' && name === 'own card') continue
            // A dock grown over the corner of your board sizes your cards anew to keep them clear of it; they stay in place.
            if (name === 'own card' && shown.dockOver && box !== null) {
              const was = quiet.still[name] ?? null
              const corner = (at: Box): Box => [at[0], at[1], 0, 0]
              expect(same(corner(box), was === null ? null : corner(was)), `${label}: own card moved`).toBe(
                true,
              )
              continue
            }
            expect(
              same(box, quiet.still[name] ?? null),
              `${label}: ${name} moved, ${box} against ${quiet.still[name]}`,
            ).toBe(true)
          }
        }
      })
    }
  }

  test('brings the Stack tab forward for a card`s question, answers under its card, and gives the tab back', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1400, height: 900 })
    await show(page, 'seats=2&board=duel', 'ask-may')
    await expect(page.getByRole('tab', { name: /^Stack/ })).toHaveAttribute('aria-selected', 'true')
    const line = page.locator('[data-slot="decision-panel"] [data-slot="decision-line"]')
    await expect(line).toHaveAttribute('data-home', 'panel')
    await expect(page.locator('[data-slot="decision-detail"] [data-slot="asked-clause"]')).toHaveText(
      /you may pay .*If you do, draw a card\./,
    )
    // The dock says where to answer; A takes the focus there.
    await expect(page.locator('[data-slot="answer-jump"]')).toContainText('in the Stack panel')
    await page.keyboard.press('n')
    await expect(page.getByRole('tab', { name: /^Log/ })).toHaveAttribute('aria-selected', 'true')
  })

  test('marks the spell`s own "may" and none of a commander`s words for the rule`s return question', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1400, height: 900 })
    const clause = page.locator('[data-slot="decision-detail"] [data-slot="asked-clause"]')
    await show(page, 'seats=2&board=duel', 'ask-path')
    await expect(clause).toHaveText(/^Its controller may search .*then shuffle\.$/)
    await show(page, 'seats=2&board=duel', 'ask-commander')
    await expect(page.locator('[data-slot="decision-detail"] [data-slot="detail-rules"]')).toContainText(
      'you may draw a card',
    )
    await expect(clause).toHaveCount(0)
  })

  test('answers every kind in the bar on a phone, the payment in a sheet of at most 330 px', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    const quiet = await show(page, 'seats=2&board=duel', null)
    expect(quiet.strip?.[3]).toBe(28)
    for (const prompt of [
      ...(PROMPTS.slice(1) as string[]),
      'priority',
      'attack',
      'block',
      'mulligan',
      'reassemble',
    ]) {
      const shown = await show(page, 'seats=2&board=duel', prompt)
      const label = `${prompt} on a phone`
      expect(shown.homes, label).toEqual(['bar'])
      expect(shown.hidden, label).toEqual([])
      expect(
        same(shown.still['controls'] ?? null, quiet.still['controls'] ?? null),
        `${label}: the bar moved`,
      ).toBe(true)
      // A window over the boards trades the strip with your board; the game moments of combat and the opening hand are tables of their own.
      if (!shown.overlay && !GAME_ASKS.has(prompt))
        expect(same(shown.strip, quiet.strip), `${label}: the strip moved`).toBe(true)
      if (prompt === 'pay') {
        expect(shown.sheet, label).not.toBeNull()
        expect(shown.sheet?.[3] ?? 0, label).toBeLessThanOrEqual(331)
      } else expect(shown.sheet, label).toBeNull()
    }
    // The handle folds the payment's sheet.
    await show(page, 'seats=2&board=duel', 'pay')
    const handle = page.locator('[data-slot="sheet-grab"]')
    await handle.click()
    await expect(handle).toHaveAttribute('aria-expanded', 'false')
  })

  // The object of the pointed picture is lifted over the scrim: it may not reach over the window that asks.
  for (const [width, height] of [
    [390, 844],
    [844, 390],
    [1280, 720],
    [1400, 900],
  ] as const)
    test(`keeps every picture of a choice window on top while one is pointed at, at ${width}x${height}`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height })
      await show(page, 'seats=2&board=duel', 'cards-graveyard', 'folded')
      const pictures = page.locator('[data-slot="choice-overlay"] button[data-candidate]')
      await expect(pictures.nth(1)).toBeVisible()
      const count = await pictures.count()
      expect(count).toBeGreaterThan(1)
      for (let at = 0; at < count; at += 1) {
        await pictures.nth(at).hover()
        const covered = await pictures.evaluateAll((all) =>
          all.flatMap((picture, index) => {
            const box = picture.getBoundingClientRect()
            const over = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
            return over?.closest('[data-slot="choice-overlay"]') == null ? [index] : []
          }),
        )
        expect(covered, `picture ${at} pointed at`).toEqual([])
      }
    })

  for (const [width, height] of [
    [390, 844],
    [360, 740],
  ] as const)
    test(`lays no line of the combat bar over another with four seats at ${width}x${height}`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height })
      await show(page, 'seats=4&board=duel', 'attack')
      const lines = () =>
        page.locator('[data-slot="combat-bar"]').evaluate((bar) => {
          const box = (query: string) => bar.querySelector(query)?.getBoundingClientRect()
          const answers = [...bar.querySelectorAll('[data-answers]')].map((one) =>
            one.getBoundingClientRect(),
          )
          return {
            words: box('[data-slot="prompt-text"]')?.bottom ?? Infinity,
            helpers: box('[data-slot="attack-at"]')?.top ?? -Infinity,
            under: box('[data-slot="attack-at"]')?.bottom ?? Infinity,
            answers: Math.min(...answers.map((one) => one.top)),
            foot: Math.max(...answers.map((one) => one.bottom)) - bar.getBoundingClientRect().bottom,
          }
        })
      for (const step of ['nothing chosen', 'all chosen']) {
        const at = await lines()
        expect(at.words, step).toBeLessThanOrEqual(at.helpers + 1)
        expect(at.under, step).toBeLessThanOrEqual(at.answers + 1)
        expect(at.foot, step).toBeLessThanOrEqual(1)
        if (step === 'nothing chosen')
          await page.getByRole('button', { name: 'Choose all attackers', exact: true }).click()
      }
    })

  for (const [seats, whole] of [
    [4, true],
    [5, true],
    [6, false],
  ] as const)
    test(`shows whom to attack in a row of its own that never widens the bar, ${seats} seats at 360x740`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 360, height: 740 })
      await show(page, `seats=${seats}`, 'attack')
      const row = () =>
        page.locator('[data-slot="attack-at"]').evaluate((at) => {
          const home = at.closest('[data-slot="combat-bar"]')?.getBoundingClientRect()
          const all = [...(home === undefined ? [] : at.parentElement!.children)]
          const right = at.getBoundingClientRect().right
          return {
            past: all.filter((one) => one.getBoundingClientRect().right > (home?.right ?? 0) + 1).length,
            cut: [...at.children].filter((one) => one.getBoundingClientRect().right > right + 1).length,
          }
        })
      for (const step of ['nothing chosen', 'all chosen']) {
        const at = await row()
        expect(at.past, `${step}: past the edge of the bar`).toBe(0)
        // One that is cut across says that the row goes on.
        expect(at.cut, `${step}: cut`).toBeLessThanOrEqual(whole ? 0 : 1)
        if (step === 'nothing chosen')
          await page.getByRole('button', { name: 'Choose all attackers', exact: true }).click()
      }
    })

  for (const [width, height] of [
    [390, 844],
    [360, 740],
  ] as const)
    test(`asks whom to attack clear of the players it names, however long the name, at ${width}x${height}`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height })
      await show(page, 'seats=4&pod=worst', 'attack')
      const players = page.locator('[data-slot="attack-at"] button')
      const words = page.locator('[data-slot="combat-bar"] [data-slot="prompt-text"]')
      for (let at = 0; at < (await players.count()); at += 1) {
        await players.nth(at).click()
        const name = (await players.nth(at).textContent()) ?? ''
        await expect(words).toContainText(name)
        const over = await words.evaluate((text) => {
          const mine = text.getBoundingClientRect()
          const bar = text.closest('[data-slot="combat-bar"]')
          return [...(bar?.querySelectorAll('button') ?? [])]
            .filter((one) => {
              const box = one.getBoundingClientRect()
              const wide = Math.min(box.right, mine.right) - Math.max(box.left, mine.left)
              return wide > 0 && Math.min(box.bottom, mine.bottom) - Math.max(box.top, mine.top) > 1
            })
            .map((one) => one.textContent)
        })
        expect(over, `the words lie over, for ${name}`).toEqual([])
      }
    })

  for (const [table, query] of [
    ['a duel', 'seats=2&board=duel'],
    ['a grid of four', 'seats=4&permanents=16'],
  ] as const) {
    test(`quotes the asked clause on the question's line of a phone's bar or in the window over it in ${table}, nothing pushed off`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 390, height: 844 })
      const quiet = await show(page, query, null)
      for (const prompt of ['asked-number', 'asked-cards']) {
        const shown = await show(page, query, prompt)
        const label = `${prompt} in ${table}`
        expect(shown.homes, label).toEqual(['bar'])
        expect(shown.hidden, label).toEqual([])
        expect(shown.homeScrolls, `${label}: the bar scrolls`).toBe(false)
        expect(
          same(shown.still['controls'] ?? null, quiet.still['controls'] ?? null),
          `${label}: the bar moved`,
        ).toBe(true)
        // A number stands in a window over the bar, which quotes the clause itself.
        if (prompt === 'asked-number') {
          await expect(page.locator('[data-slot="decision-window"] [data-slot="asked-quote"]')).toContainText(
            'Put up to two +1/+1 counters',
          )
          continue
        }
        // The quote stands whole under the question, above the answers, inside the bar and the window.
        const placed = await page.evaluate(() => {
          const rect = (selector: string) => document.querySelector(selector)?.getBoundingClientRect() ?? null
          const quote = rect('[data-slot="decision-line"] [data-slot="asked-quote"]')
          const words = rect('[data-slot="decision-line"] [data-slot="prompt-text"]')
          const bar = rect('[data-area="controls"]')
          const said = document.querySelector('[data-slot="decision-line"] [data-slot="asked-quote-words"]')
          const answers = rect('[data-slot="decision-line"] [data-slot="prompt-actions"] > button')
          if (quote === null || words === null || bar === null) return null
          return {
            under: quote.top >= words.bottom - 0.5,
            whole: said !== null && said.scrollHeight <= said.clientHeight + 1,
            inside:
              quote.left >= bar.left &&
              quote.right <= bar.right + 0.5 &&
              quote.right <= window.innerWidth &&
              quote.bottom <= (answers?.top ?? bar.bottom) + 0.5,
          }
        })
        expect(placed, label).toEqual({ under: true, whole: true, inside: true })
      }
      // A press opens the spell's words with the clause marked, inside the window.
      await show(page, query, 'asked-cards')
      await page.locator('[data-slot="decision-line"] [data-slot="asked-quote"]').click()
      const whole = page.locator('[data-slot="asked-quote-whole"]')
      await expect(whole.locator('[data-slot="asked-clause"]')).toContainText('put a card from your hand')
      const box = await whole.boundingBox()
      expect(
        box !== null && box.y >= 0 && box.x >= 0 && box.x + box.width <= 390 && box.y + box.height <= 844,
      ).toBe(true)
    })
  }
})

test.describe('the dock above the pass controls', () => {
  for (const table of ['seats=2&board=duel', 'seats=4']) {
    test(`never scrolls for a request or its switches on ${table}`, async ({ page }) => {
      await page.setViewportSize({ width: 1400, height: 900 })
      for (const ask of ['goback=ask', 'goback=wait', 'takeback=1', 'prompt=priority']) {
        await page.goto(`${DEV_WEB_URL}/dev/table?${table}&${ask}`)
        const upper = page.locator('[data-slot="dock-upper"]')
        await upper.waitFor()
        await expect
          .poll(() => upper.evaluate((zone) => zone.scrollHeight - zone.clientHeight), { message: ask })
          .toBeLessThanOrEqual(0)
      }
    })
  }
})

test.describe('the dock above the pass controls under a finger', () => {
  test.use({ hasTouch: true })
  for (const table of ['seats=2&board=duel', 'seats=4', 'seats=4&teams=2hg', 'seats=4&boss=1']) {
    // One test a size: each opens four pages; twelve in one test pass its time limit on a busy machine.
    for (const [width, height] of [
      [1400, 900],
      [1920, 1080],
      [390, 844],
    ] as const) {
      test(`never scrolls and keeps 44 px press areas on ${table} at ${width}x${height}`, async ({
        page,
      }) => {
        await page.setViewportSize({ width, height })
        for (const ask of ['goback=ask', 'goback=wait', 'takeback=1', 'prompt=priority']) {
          await page.goto(`${DEV_WEB_URL}/dev/table?${table}&${ask}`)
          const upper = page.locator('[data-slot="dock-upper"]')
          await upper.waitFor({ state: 'attached' })
          const label = `${ask} at ${width}x${height}`
          await expect
            .poll(() => upper.evaluate((zone) => zone.scrollHeight - zone.clientHeight), { message: label })
            .toBeLessThanOrEqual(0)
          // A switch's track is small; its press area is the line around it, which the label draws.
          const short = await upper.evaluate((zone) =>
            [...zone.querySelectorAll<HTMLElement>('button:not([role="switch"]), label')]
              .filter((control) => {
                const height = control.getBoundingClientRect().height
                return height > 0 && height < 43.5
              })
              .map((control) => control.getAttribute('aria-label') ?? control.textContent ?? ''),
          )
          expect(short, `${label}: controls under 44 px`).toEqual([])
        }
      })
    }
  }
})

for (const [size, seats] of [
  [{ width: 1400, height: 900 }, 2],
  [{ width: 1280, height: 720 }, 4],
  [{ width: 390, height: 844 }, 2],
] as const) {
  test(`the word of an asking card leaves its numbers free, ${size.width} px, ${seats} seats`, async ({
    page,
  }) => {
    await page.setViewportSize(size)
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=${seats}&prompt=ask-may`)
    await expect(page.locator('[data-slot="ask-marks"]')).toHaveCount(1)
    const met = await page.evaluate(() => {
      const overlaps: string[] = []
      let words = 0
      for (const card of document.querySelectorAll<HTMLElement>(
        '[data-slot="table-grid"] [data-object-id]',
      )) {
        const mark = getComputedStyle(card, '::after')
        const numbers = card.querySelector('[data-slot="card-pt"]')
        if (!mark.content.startsWith('"') || mark.content === '""' || numbers === null) continue
        words += 1
        const box = card.getBoundingClientRect()
        const corner = numbers.getBoundingClientRect()
        const wide = mark.boxSizing === 'border-box' ? 0 : 16
        const right = box.left + parseFloat(mark.left) + parseFloat(mark.width) + wide
        const bottom = box.bottom - parseFloat(mark.bottom)
        if (right > corner.left + 1 && bottom > corner.top + 1) overlaps.push(mark.content)
      }
      return { words, overlaps }
    })
    expect(met.words).toBeGreaterThan(0)
    expect(met.overlaps).toEqual([])
  })
}
