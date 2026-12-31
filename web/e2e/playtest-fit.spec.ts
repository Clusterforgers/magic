// Goal: the overlaps the playtest screenshots showed stay fixed at the sizes of the design: a card's type line ends above the mana symbols at its foot, the crown and tax of a commander in the hand lie clear of its power and toughness, a compact tapped land laid out on a phone shows its Tapped chip whole and a tapped attacker or blocker its combat mark beside its stats, a pod of the four-seat table keeps its zone chips inside it, the lobby's Ready bar stays inside the deck column, a phone's turn badge shows whose turn it is uncut, and a boss's empty side keeps its pod and a quarter of the room from the opening hands to the first turn, the opening hand centred over the table.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { openingProblems } from './openingFit'
import { DEV_WEB_URL } from './ports'

interface Size {
  width: number
  height: number
}

const SIZES: readonly Size[] = [
  { width: 1920, height: 1080 },
  { width: 1440, height: 900 },
  { width: 1366, height: 768 },
  { width: 1280, height: 720 },
  { width: 1024, height: 768 },
  { width: 390, height: 844 },
]

const label = (size: Size): string => `${size.width}x${size.height}`

/** Where every card and its marks stand, as one string. */
const placeOfCards = (page: Page): Promise<string> =>
  page.evaluate(() =>
    [...document.querySelectorAll('[data-object-id], [data-slot="card-face"] *')]
      .map((element) => {
        const { left, top, width, height } = element.getBoundingClientRect()
        return `${Math.round(left)},${Math.round(top)},${Math.round(width)},${Math.round(height)}`
      })
      .join(';'),
  )

/** Sets the window's size and waits until the cards stand still: the table lays itself out again over several frames. */
async function atSize(page: Page, size: Size): Promise<void> {
  await page.setViewportSize(size)
  await page.waitForTimeout(250)
  let before = await placeOfCards(page)
  for (let tries = 0; tries < 30; tries += 1) {
    await page.waitForTimeout(150)
    const now = await placeOfCards(page)
    if (now === before) return
    before = now
  }
}

test.describe('the duel table', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto(`${DEV_WEB_URL}/dev/table?board=duel`)
    await page.waitForSelector('[data-slot="mana-strip"]')
  })

  test('a name breaks between words, and a land of a pile shows its whole name line', async ({ page }) => {
    for (const size of SIZES) {
      await atSize(page, size)
      const broken = await page.evaluate(() =>
        Array.from(document.querySelectorAll<HTMLElement>('[data-name] .truncate')).flatMap((word) => {
          const line = parseFloat(getComputedStyle(word).lineHeight)
          return word.getBoundingClientRect().height > line * 1.5 ? [word.textContent ?? ''] : []
        }),
      )
      expect(broken, label(size)).toEqual([])
      const covered = await page.evaluate(() =>
        Array.from(document.querySelectorAll<HTMLElement>('ul[style*="grid-template-rows"] > li')).flatMap(
          (item, at, all) => {
            const next = all[at + 1]
            const name = item.querySelector<HTMLElement>('[data-name]')
            if (
              next === undefined ||
              name === null ||
              next.getBoundingClientRect().left !== item.getBoundingClientRect().left
            )
              return []
            return name.getBoundingClientRect().bottom > next.getBoundingClientRect().top + 0.5
              ? [name.textContent ?? '']
              : []
          },
        ),
      )
      expect(covered, label(size)).toEqual([])
    }
  })

  test('a type line ends above the mana symbols of its card', async ({ page }) => {
    for (const size of SIZES) {
      await atSize(page, size)
      const clashes = await page.evaluate(() =>
        Array.from(document.querySelectorAll<HTMLElement>('[data-slot="mana-strip"]')).flatMap((strip) => {
          const line = strip.parentElement?.querySelector<HTMLElement>('[data-slot="card-type-line"]')
          if (line === null || line === undefined) return []
          const top = strip.getBoundingClientRect().top
          const bottom = line.getBoundingClientRect().bottom
          return bottom > top + 0.5 ? [`${line.textContent ?? ''}: ${bottom} > ${top}`] : []
        }),
      )
      expect(clashes, label(size)).toEqual([])
    }
  })

  test('the tax of a commander in the hand lies clear of its cost, its type line and its power and toughness', async ({
    page,
  }) => {
    for (const size of SIZES) {
      await atSize(page, size)
      const clashes = await page.evaluate(() =>
        Array.from(document.querySelectorAll<HTMLElement>('[data-slot="hand-commander-tax"]')).flatMap(
          (pill) => {
            const face = pill.parentElement?.querySelector<HTMLElement>('[data-slot="card-face"]')
            const a = pill.getBoundingClientRect()
            return [
              face?.lastElementChild,
              face?.querySelector('[aria-label^="Mana cost"]'),
              face?.querySelector('[data-slot="card-type-line"]'),
            ].flatMap((part) => {
              if (part === null || part === undefined) return []
              const b = part.getBoundingClientRect()
              // The fan turns the cards by a degree or two, which makes each box a pixel or two larger than its part.
              const [wide, high] = [
                Math.min(a.right, b.right) - Math.max(a.left, b.left),
                Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top),
              ]
              return wide > 2 && high > 2
                ? [`${part.getAttribute('aria-label') ?? part.textContent ?? ''}`]
                : []
            })
          },
        ),
      )
      expect(clashes, label(size)).toEqual([])
    }
  })

  test('a phone shows the whole of whose turn it is', async ({ page }) => {
    // The route's Effects button stands in the bar's tool slot, which is empty and hidden in a game: the bar is judged as a game draws it.
    await page.addStyleTag({ content: '[data-slot="bar-tools"] { display: none !important; }' })
    await atSize(page, { width: 390, height: 844 })
    // The words up to the turn number ("Bo's turn · Round 5") end inside the pill; the step after them may be cut.
    const room = await page.evaluate(() => {
      const pill = document.querySelector<HTMLElement>('[data-slot="banner"] > *')
      const text = pill === null ? null : document.createTreeWalker(pill, NodeFilter.SHOW_TEXT).nextNode()
      if (pill === null || text === null || text.textContent === null) return null
      const words = text.textContent
      const second = words.indexOf('·', words.indexOf('·') + 1)
      const range = document.createRange()
      range.setStart(text, 0)
      range.setEnd(text, second === -1 ? words.length : second)
      return {
        words,
        end: range.getBoundingClientRect().right,
        edge: pill.getBoundingClientRect().right - parseFloat(getComputedStyle(pill).paddingRight) + 0.5,
      }
    })
    expect(room).not.toBeNull()
    expect(room?.words ?? '').toContain('turn')
    expect(room?.end ?? Infinity).toBeLessThanOrEqual(room?.edge ?? 0)
  })
})

test('the Ready bar stays inside the deck column of the lobby', async ({ page }) => {
  await page.goto(`${DEV_WEB_URL}/dev/lobby`)
  await page.waitForSelector('[data-slot="ready-bar"]')
  for (const size of SIZES.filter((each) => each.width >= 1000)) {
    await atSize(page, size)
    const sides = await page.evaluate(() => {
      const bar = document.querySelector('[data-slot="ready-bar"]')?.getBoundingClientRect()
      const column = document.querySelector('[data-slot="lobby-deck"]')?.getBoundingClientRect()
      if (bar === undefined || column === undefined) return null
      return { left: bar.left - column.left, right: column.right - bar.right }
    })
    expect(sides, label(size)).not.toBeNull()
    expect(sides?.left ?? -1, label(size)).toBeGreaterThanOrEqual(-0.5)
    expect(sides?.right ?? -1, label(size)).toBeGreaterThanOrEqual(-0.5)
  }
})

test('a compact tapped land on a phone shows its Tapped chip whole', async ({ page }) => {
  // A phone folds lands into the pods' chips until the viewer's "Show lands" lays them out (docs/web.md, Lands fold).
  await page.addInitScript(() => localStorage.setItem('mtg.lands', 'show'))
  await page.goto(`${DEV_WEB_URL}/dev/table?board=duel`)
  await page.waitForSelector('[data-slot="mana-strip"]')
  await atSize(page, { width: 390, height: 844 })
  const { cut, shown } = await page.evaluate(() => {
    const chips = [
      ...document.querySelectorAll<HTMLElement>(
        '[data-slot="card-face"][data-turned] [data-slot="card-status"]',
      ),
    ]
    // A face too short for even one row of marks drops them (their words stay in the card's name): not drawn, not cut.
    const drawn = chips.filter((chip) => chip.getBoundingClientRect().height > 0)
    return {
      cut: drawn.filter((chip) => {
        const art = chip.closest<HTMLElement>('[data-slot="card-art"]')
        if (art === null) return false
        const mine = chip.getBoundingClientRect()
        const room = art.getBoundingClientRect()
        return mine.bottom > room.bottom + 0.5 || mine.right > room.right + 0.5
      }).length,
      shown: drawn.filter((chip) => chip.textContent === 'Tapped').length,
    }
  })
  expect(cut).toBe(0)
  expect(shown, 'a tapped land wide enough for the mark shows it').toBeGreaterThan(0)
})

test('a tapped attacker and a tapped blocker on a phone show their combat marks whole beside the stats', async ({
  page,
}) => {
  await page.goto(`${DEV_WEB_URL}/dev/table?board=duel`)
  await page.waitForSelector('[data-slot="mana-strip"]')
  await atSize(page, { width: 390, height: 844 })
  const { cut, shown } = await page.evaluate(() => {
    const marks = [
      ...document.querySelectorAll<HTMLElement>(
        '[data-slot="card-face"][data-turned] [data-slot="card-turned-mark"]',
      ),
    ]
    // A mark wrapped onto the row's hidden second line is not drawn; one on the first line lies whole on the face.
    const drawn = marks.filter((mark) => {
      const at = mark.getBoundingClientRect()
      const row = mark.parentElement?.getBoundingClientRect()
      return at.height > 0 && row !== undefined && at.top < row.bottom - 0.5
    })
    return {
      cut: drawn.flatMap((mark) => {
        const face = mark.closest<HTMLElement>('[data-slot="card-face"]')
        const stat = face?.lastElementChild?.getBoundingClientRect()
        const box = face?.getBoundingClientRect()
        const at = mark.getBoundingClientRect()
        if (box === undefined || stat === undefined) return []
        const outside = at.left < box.left - 0.5 || at.right > box.right + 0.5 || at.bottom > box.bottom + 0.5
        const overStat = stat.height > 4 && at.right > stat.left + 0.5 && at.bottom > stat.top + 0.5
        return outside || overStat ? [mark.title] : []
      }),
      shown: drawn.map((mark) => mark.title),
    }
  })
  expect(cut).toEqual([])
  expect(shown).toContain('Attacking')
  expect(shown).toContain('Blocking')
})

test('a seat pod keeps its zone chips inside the pod on the four-seat table', async ({ page }) => {
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4`)
  await page.waitForSelector('[data-seat][data-you]')
  for (const size of [
    { width: 1440, height: 900 },
    { width: 1920, height: 1080 },
  ]) {
    await atSize(page, size)
    const outside = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('[data-seat]')].flatMap((pod) => {
        const box = pod.getBoundingClientRect()
        return [...pod.querySelectorAll<HTMLElement>('[data-zone]')]
          .filter((zone) => {
            const at = zone.getBoundingClientRect()
            return at.width > 0 && (at.bottom > box.bottom + 0.5 || at.right > box.right + 0.5)
          })
          .map(() => pod.getAttribute('data-seat'))
      }),
    )
    expect(outside, label(size)).toEqual([])
  }
})

test("the boss's empty side keeps its room and pod at the opening hands and on the first turn, the opening hand centred over the table", async ({
  page,
}) => {
  // The owner's report: a Delves fight against one boss at the opening hands, the boss's empty row a thin strip and the
  // opening hand squeezed into it (docs/web.md, Boss mode and Opening hands).
  for (const size of [
    { width: 2560, height: 1440 },
    { width: 1920, height: 1080 },
    { width: 1366, height: 768 },
    { width: 1024, height: 768 },
  ]) {
    const rows: number[] = []
    for (const stage of ['prompt=mulligan', 'prompt=priority&turn=you']) {
      await page.setViewportSize(size)
      await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&boss=0&rework=1&bare=1&${stage}`)
      await page.waitForSelector('[data-slot="boss-frame"]')
      await atSize(page, size)
      const seen = await page.evaluate(() => {
        const height = (name: string): number =>
          document.querySelector(`[data-area="${name}"]`)?.getBoundingClientRect().height ?? 0
        const frame = document.querySelector('[data-slot="boss-frame"]')
        return {
          opponents: height('opponents'),
          own: height('own'),
          pod: frame?.querySelector('[data-slot="pod-column"]') != null,
          empty: frame?.textContent?.includes('No permanents') === true,
        }
      })
      expect(seen.pod, `${label(size)} ${stage}: the boss's pod column`).toBe(true)
      expect(seen.empty, `${label(size)} ${stage}: the quiet empty board`).toBe(true)
      expect(seen.opponents, `${label(size)} ${stage}: the boss's share`).toBeGreaterThanOrEqual(
        0.25 * (seen.opponents + seen.own),
      )
      expect(seen.opponents).toBeLessThanOrEqual(seen.own)
      rows.push(Math.round(seen.opponents))
      if (stage === 'prompt=mulligan') {
        await expect.poll(() => openingProblems(page, 64), { message: label(size) }).toEqual([])
      }
    }
    // The boss's row stands where it stood from the opening hands to the first turn.
    expect(
      Math.abs((rows[0] ?? 0) - (rows[1] ?? 0)),
      `${label(size)}: the boss's row moves`,
    ).toBeLessThanOrEqual(8)
  }
})
