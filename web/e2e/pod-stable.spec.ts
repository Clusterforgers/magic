// Goal: the pods, their rows, their zone pictures and the tiles hold still: once the development table has settled no box of them changes for seconds, at whole and fractional device pixel ratios, in a duel, a grid, Two-Headed Giant, a focus table and a boss fight; a window resized and put back draws the same boxes again; and through the thirty states of the layout script (mana floats, lands tap, cards move) a pod changes its size only with its column, a line pod never.
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

/** The boxes that must hold still: every pod, its column, its rows and corner, the zone pictures and the tiles. */
const BOXES = [
  'section[data-seat]',
  '[data-slot="pod-column"]',
  '[data-slot="pod-name-row"]',
  '[data-slot="pod-life-row"]',
  '[data-slot="pod-mana"]',
  '[data-slot="pod-more"]',
  '[data-slot="pod-counts"]',
  '[data-slot="pod-head"]',
  '[data-slot="pod-zones"]',
  '[data-slot="pod-figures"]',
  '[data-slot="seat-corner"]',
  '[data-slot="corner-chips"]',
  '[data-slot="seat-corner"] [data-zone]',
  '[data-seat-tile]',
].join(', ')

const SCENES = [
  ['a duel', 'seats=2'],
  ['a duel on your turn with mana floating', 'seats=2&turn=you&prompt=priority'],
  ['three seats', 'seats=3'],
  ['four seats', 'seats=4'],
  ['Two-Headed Giant', 'seats=4&teams=2hg'],
  ['five seats', 'seats=5'],
  ['six seats', 'seats=6'],
  ['a boss fight', 'seats=4&boss=2'],
] as const

/** Window sizes with the device pixel ratio of a display scaled to 125 % or 150 %, where boxes fall between pixels. */
const SIZES = [
  [1280, 720, 1],
  [1536, 864, 1.25],
  [1280, 720, 1.5],
  [1920, 1080, 1],
  [768, 1024, 1],
  [390, 844, 3],
] as const

/** Starts a recorder in the page: every animation frame it compares the boxes with the frame before and counts the changes. */
async function record(page: Page): Promise<void> {
  await page.evaluate((selector) => {
    const state = { changes: 0, last: '', what: [] as string[], run: true }
    Object.assign(window, { __podBoxes: state })
    const look = (): void => {
      if (!state.run) return
      const now = [...document.querySelectorAll<HTMLElement>(selector)]
        .map((box) => {
          const rect = box.getBoundingClientRect()
          const name = box.dataset['slot'] ?? box.dataset['zone'] ?? `pod ${box.dataset['seat'] ?? ''}`
          // Tenths of a px: a box that breathes by a fraction between frames is a change too.
          return `${name} ${[rect.x, rect.y, rect.width, rect.height].map((side) => Math.round(side * 10) / 10).join(' ')}`
        })
        .join('|')
      if (state.last !== '' && now !== state.last) {
        state.changes += 1
        const before = state.last.split('|')
        const moved = now.split('|').find((box, at) => box !== before[at])
        if (state.what.length < 5)
          state.what.push(`${before.find((box) => !now.includes(box)) ?? '?'} -> ${moved ?? '?'}`)
      }
      state.last = now
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  }, BOXES)
}

/** Stops the recorder and gives the changes it saw and the boxes of its last frame. */
async function recorded(page: Page): Promise<{ changes: number; what: string[]; last: string }> {
  return page.evaluate(() => {
    const state = (
      window as unknown as { __podBoxes: { changes: number; what: string[]; last: string; run: boolean } }
    ).__podBoxes
    state.run = false
    return { changes: state.changes, what: state.what, last: state.last }
  })
}

/** Waits until the table has drawn its pods and the first measures have answered. */
async function settle(page: Page): Promise<void> {
  await page.locator('[data-seat], [data-seat-tile]').first().waitFor({ state: 'attached' })
  await page.waitForTimeout(900)
}

/** Sets the window and the device pixel ratio of the open page, as a display of another scaling would. */
async function resize(page: Page, width: number, height: number, scale: number): Promise<void> {
  const session = await page.context().newCDPSession(page)
  await session.send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: scale,
    mobile: false,
  })
  await session.detach()
}

for (const [name, query] of SCENES) {
  test(`${name} holds its pods still at every size`, async ({ page }) => {
    test.setTimeout(150_000)
    await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
    for (const [width, height, scale] of SIZES) {
      const at = `${width}x${height} (x${scale})`
      await resize(page, width, height, scale)
      await settle(page)
      await record(page)
      await page.waitForTimeout(2200)
      const still = await recorded(page)
      expect(still.last, at).not.toBe('')
      expect(still.what, `${at}: boxes that changed while nothing happened`).toEqual([])
      expect(still.changes, at).toBe(0)
      // A resize and back: the same window draws the same boxes, and they hold again.
      await resize(page, width - 96, height - 64, scale)
      await page.waitForTimeout(600)
      await resize(page, width, height, scale)
      await page.waitForTimeout(1000)
      await record(page)
      await page.waitForTimeout(1000)
      const again = await recorded(page)
      expect(again.what, `${at}: boxes that changed after the resize settled`).toEqual([])
      expect(again.last, `${at}: the boxes after a resize and back`).toBe(still.last)
    }
  })
}

interface PodBox {
  seat: string
  variant: string
  width: number
  height: number
  column: number | null
  picture: string
}

/** Every pod's size, the height of its column (a panel's) and the width of its corner's pictures. */
async function pods(page: Page): Promise<PodBox[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>('section[data-seat]')].map((pod) => {
      const rect = pod.getBoundingClientRect()
      const column = pod.closest<HTMLElement>('[data-slot="pod-column"]')
      return {
        seat: pod.dataset['seat'] ?? '',
        variant: pod.dataset['variant'] ?? '',
        width: Math.round(rect.width),
        height: Math.round(rect.height),
        column: column === null ? null : column.clientHeight,
        picture: pod.querySelector<HTMLElement>('[data-slot="seat-corner"]')?.dataset['picture'] ?? 'chips',
      }
    }),
  )
}

for (const seats of [2, 4]) {
  for (const [width, height] of [
    [1280, 720],
    [1400, 900],
    [390, 844],
  ] as const) {
    test(`play moves no pod of ${seats} seats at ${width}x${height}`, async ({ page }) => {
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
          // A panel follows its column and nothing else; the chips under its pictures may add their one row.
          if (pod.column === was.column) {
            expect(pod.picture, where).toBe(was.picture)
            if (pod.variant === 'line') expect(pod.height, where).toBe(was.height)
          }
        }
        before = now
      }
    })
  }
}
