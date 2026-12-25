// Goal: the pods, their rows, the counts of their piles and the tiles hold still: the development table comes to rest and then no layout box of them changes for seconds, on plain displays and ones scaled 1.25, 1.5, 2 and 3 times, in a duel, a grid, Two-Headed Giant, a focus table and a boss fight; after a resize and back they come to rest again; and through the thirty states of the layout script (mana floats, lands tap, cards move) a pod keeps its width, a panel keeps the place of its piles while its column stays and a line pod never changes its height.
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

/** The boxes that must hold still: every pod, its column, its rows, the counts of its piles and the tiles. */
const BOXES = [
  'section[data-seat]',
  '[data-slot="pod-column"]',
  '[data-slot="pod-name-row"]',
  '[data-slot="pod-life-row"]',
  '[data-slot="pod-mana"]',
  '[data-slot="pod-more"]',
  '[data-slot="pod-marks"]',
  '[data-slot="pod-head"]',
  '[data-slot="pod-zones"]',
  '[data-slot="pod-figures"]',
  '[data-slot="seat-corner"]',
  '[data-slot="corner-commander"]',
  '[data-slot="seat-corner"] [data-zone]',
  '[data-seat-tile]',
].join(', ')

/** A device pixel ratio of a scaled display or a phone, where boxes fall between pixels, with a window to look at there. */
const SCALED = {
  laptop: [1536, 864, 1.25],
  small: [1280, 720, 1.5],
  tablet: [768, 1024, 2],
  phone: [390, 844, 3],
} as const

/** Each table and the scaled display it is also looked at on. */
const SCENES = [
  ['a duel', 'seats=2', 'laptop'],
  ['a duel on your turn with mana floating', 'seats=2&turn=you&prompt=priority', 'small'],
  ['three seats', 'seats=3', 'phone'],
  ['four seats', 'seats=4', 'laptop'],
  ['Two-Headed Giant', 'seats=4&teams=2hg', 'tablet'],
  ['five seats', 'seats=5', 'phone'],
  ['six seats', 'seats=6', 'tablet'],
  ['a boss fight', 'seats=4&boss=2', 'phone'],
] as const

/** The window sizes every table is looked at on an unscaled display. */
const SIZES = [
  [1280, 720],
  [1920, 1080],
  // A large screen draws its pod columns wider and their pods larger (`podScale`).
  [2560, 1440],
] as const

/**
 * How long no box may change before the pods count as at rest, in ms: past the 800 ms in which a board fits afresh
 * after a resize (`RESIZE_SETTLE_MS`) and the next tick of the clocks, which redraws it.
 */
const REST_MS = 2000

/** What the recorder keeps on `window`. */
interface Recorder {
  changes: number
  changedAt: number
  last: string
  what: string[]
}

/**
 * Starts a recorder in the page: every animation frame it compares the layout boxes with the frame before, counts the
 * changes and keeps the time of the last. A layout box is where the page lays the element out in whole px, so a pod
 * that flinches under an attack (a scale, `feel-attacked`) is not a change and a row that moves or resizes is.
 */
async function record(page: Page): Promise<void> {
  await page.evaluate((selector) => {
    const state: Recorder = { changes: 0, changedAt: performance.now(), last: '', what: [] }
    Object.assign(window, { __podBoxes: state })
    const box = (element: HTMLElement): string => {
      let left = 0
      let top = 0
      for (let at: HTMLElement | null = element; at !== null; at = at.offsetParent as HTMLElement | null) {
        left += at.offsetLeft - at.scrollLeft
        top += at.offsetTop - at.scrollTop
      }
      const name =
        element.dataset['slot'] ?? element.dataset['zone'] ?? `pod ${element.dataset['seat'] ?? ''}`
      return `${name} ${left} ${top} ${element.offsetWidth} ${element.offsetHeight}`
    }
    const look = (): void => {
      const boxes = [...document.querySelectorAll<HTMLElement>(selector)].map(box)
      const now = boxes.join('|')
      if (now !== state.last) {
        if (state.last !== '') {
          state.changes += 1
          const before = state.last.split('|')
          state.what = [
            ...state.what,
            `${before.find((each) => !boxes.includes(each)) ?? '(none)'} -> ${boxes.find((each) => !before.includes(each)) ?? '(none)'}`,
          ].slice(-4)
        }
        state.changedAt = performance.now()
        state.last = now
      }
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  }, BOXES)
}

/** What the recorder has seen, and how long ago the last change was in ms. */
async function recorded(page: Page): Promise<Recorder & { quiet: number }> {
  return page.evaluate(() => {
    const state = (window as unknown as { __podBoxes: Recorder }).__podBoxes
    return { ...state, quiet: performance.now() - state.changedAt }
  })
}

/**
 * Waits until the pods have drawn and no box has changed for `REST_MS`: the table has answered its measures.
 * Boxes that keep changing never get there, and the wait fails with the last changes.
 */
async function settled(page: Page, where: string): Promise<Recorder> {
  await expect
    .poll(
      async () => {
        const seen = await recorded(page)
        return seen.last !== '' && seen.quiet >= REST_MS ? 'still' : seen.what.join('; ') || 'no pods yet'
      },
      { message: `${where}: the pods never came to rest`, timeout: 20_000, intervals: [200] },
    )
    .toBe('still')
  return recorded(page)
}

/** Sets the window's size; the rest that follows counts from here, not from the boxes of the size before. */
async function resize(page: Page, width: number, height: number): Promise<void> {
  await page.setViewportSize({ width, height })
  await page.evaluate(() => {
    ;(window as unknown as { __podBoxes: Recorder }).__podBoxes.changedAt = performance.now()
  })
}

/** Looks at the open table at one window size: its pods come to rest, hold for seconds, and do so again after a resize and back. */
async function holdsStill(page: Page, width: number, height: number, where: string): Promise<void> {
  await resize(page, width, height)
  const rest = await settled(page, where)
  await page.waitForTimeout(2500)
  const later = await recorded(page)
  expect(later.changes, `${where}: boxes changed while nothing happened: ${later.what.join('; ')}`).toBe(
    rest.changes,
  )
  // A resize and back: the pods come to rest again and hold. (The board split keeps the rows it drew while they fit,
  // `holdSplit`, so the heights may differ by its drift.)
  await resize(page, width - 96, height - 64)
  await page.waitForTimeout(600)
  await resize(page, width, height)
  const again = await settled(page, `${where}, resized back`)
  await page.waitForTimeout(1200)
  const last = await recorded(page)
  expect(last.changes, `${where}: boxes changed after the resize: ${last.what.join('; ')}`).toBe(
    again.changes,
  )
}

for (const [name, query, scaled] of SCENES) {
  test(`${name} holds its pods still at ${SIZES.map((size) => size.join('x')).join(', ')}`, async ({
    page,
  }) => {
    test.setTimeout(210_000)
    await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
    await page.locator('[data-seat], [data-seat-tile]').first().waitFor({ state: 'attached' })
    await record(page)
    for (const [width, height] of SIZES) await holdsStill(page, width, height, `${width}x${height}`)
  })

  const [width, height, scale] = SCALED[scaled]
  test(`${name} holds its pods still at ${width}x${height} on a display scaled ${scale} times`, async ({
    browser,
  }) => {
    test.setTimeout(90_000)
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: scale })
    const page = await context.newPage()
    await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
    await page.locator('[data-seat], [data-seat-tile]').first().waitFor({ state: 'attached' })
    await record(page)
    await holdsStill(page, width, height, `${width}x${height} (x${scale})`)
  })
}

interface PodBox {
  seat: string
  variant: string
  width: number
  height: number
  column: number | null
  /** Where the counts of a panel's piles stand under the top of the pod, in px. */
  piles: number | null
}

/** Every pod's size, the height of its column (a panel's) and the place of its piles. */
async function pods(page: Page): Promise<PodBox[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>('section[data-seat]')].map((pod) => {
      const rect = pod.getBoundingClientRect()
      const column = pod.closest<HTMLElement>('[data-slot="pod-column"]')
      const piles = pod.querySelector('[data-slot="seat-corner"]')
      return {
        seat: pod.dataset['seat'] ?? '',
        variant: pod.dataset['variant'] ?? '',
        width: Math.round(rect.width),
        height: Math.round(rect.height),
        column: column === null ? null : column.clientHeight,
        piles: piles === null ? null : Math.round(piles.getBoundingClientRect().top - rect.top),
      }
    }),
  )
}

for (const seats of [2, 4]) {
  for (const [width, height] of [
    [1280, 720],
    [390, 844],
  ] as const) {
    test(`play moves no pod of ${seats} seats at ${width}x${height}`, async ({ page }) => {
      test.setTimeout(150_000)
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?seats=${seats}&script=layout`)
      await page.waitForFunction(() => '__tableScript' in window)
      const count = await page.evaluate(
        () => (window as unknown as { __tableScript: { count: number } }).__tableScript.count,
      )
      expect(count).toBeGreaterThan(20)
      let before: PodBox[] | null = null
      for (let at = 0; at < count; at += 1) {
        await page.evaluate(
          (index) =>
            (window as unknown as { __tableScript: { go: (i: number) => boolean } }).__tableScript.go(index),
          at,
        )
        await page.waitForTimeout(400)
        const now = await pods(page)
        expect(now.length).toBeGreaterThan(0)
        for (const pod of now) {
          const was = before?.find((each) => each.seat === pod.seat && each.variant === pod.variant)
          if (was === undefined) continue
          const where = `state ${at}, seat ${pod.seat} (${pod.variant})`
          expect(pod.width, where).toBe(was.width)
          // A panel follows its column and nothing else: what it says never moves its piles.
          if (pod.column === was.column) {
            expect(pod.piles, where).toBe(was.piles)
            if (pod.variant === 'line') expect(pod.height, where).toBe(was.height)
          }
        }
        before = now
      }
    })
  }
}
