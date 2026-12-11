// Goal: the controls dock keeps one box over time: through the thirty states of the layout script (a duel, four seats, Two-Headed Giant and the boss, from 1280x720 to 1920x1080, and a phone's bar) its body has one width and one foot, fills its cell at every priority prompt and between prompts, and leaves that height only to grow for a decision that needs more; a take-back, a held stop, Full Control, the Stops panel opening and every switch in it move nothing; it never changes from one frame to the next while nothing happens; and a window resized away and back gives the box it had; the narrow dock and a phone's bar hold the usual priority sentences whole in that height.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

/** The dock's body off a phone, the bar itself on one. */
const BODY = '[data-region="controls"] [data-slot="dock-body"], [data-region="controls"][data-phone]'

/** Every distinct box (`x,y,width,height`) the dock has on the frames of `ms` milliseconds. */
function watch(page: Page, ms = 400): Promise<string[]> {
  return page.evaluate(
    ([selector, time]) =>
      new Promise<string[]>((resolve) => {
        const seen = new Set<string>()
        const until = performance.now() + time
        const frame = (): void => {
          const body = document.querySelector(selector)
          if (body !== null) {
            const { x, y, width, height } = body.getBoundingClientRect()
            seen.add([x, y, width, height].map(Math.round).join(','))
          }
          if (performance.now() < until) requestAnimationFrame(frame)
          else resolve([...seen])
        }
        requestAnimationFrame(frame)
      }),
    [BODY, ms] as const,
  )
}

/** The dock's box once it holds still for a whole watch. */
async function settled(page: Page, what: string): Promise<string> {
  let boxes: string[] = []
  await expect
    .poll(async () => (boxes = await watch(page)).length, { message: `${what} settles`, timeout: 10_000 })
    .toBe(1)
  return boxes[0] ?? ''
}

const edges = (box: string): { left: number; right: number; bottom: number; height: number } => {
  const [x = 0, y = 0, width = 0, height = 0] = box.split(',').map(Number)
  return { left: x, right: x + width, bottom: y + height, height }
}

const TABLES = {
  duel: 'board=duel',
  four: 'seats=4&permanents=20',
  '2hg': 'seats=4&teams=2hg&permanents=20',
  boss: 'seats=4&boss=1&permanents=16',
} as const

const RUNS: Array<[keyof typeof TABLES, number, number]> = [
  ['duel', 1400, 900],
  ['duel', 1920, 1080],
  ['duel', 1280, 720],
  ['duel', 390, 844],
  ['four', 1400, 900],
  ['four', 1920, 1080],
  ['2hg', 1400, 900],
  ['boss', 1400, 900],
  ['boss', 1920, 1080],
  ['boss', 390, 844],
]

test.describe('the controls dock holds still', () => {
  test.describe.configure({ timeout: 4 * 60_000 })

  for (const [table, width, height] of RUNS) {
    test(`through the layout script: ${table} at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?${TABLES[table]}&script=layout`)
      await page.waitForFunction(() => '__tableScript' in window)
      const states = await page.evaluate(() => {
        const script = (window as unknown as { __tableScript: { count: number; names?: string[] } })
          .__tableScript
        return script.count
      })
      const boxes: Array<{ state: number; prompt: string; box: string }> = []
      for (let state = 0; state < states; state += 1) {
        await page.evaluate(
          (index) =>
            (window as unknown as { __tableScript: { go: (at: number) => boolean } }).__tableScript.go(index),
          state,
        )
        const box = await settled(page, `state ${state}`)
        const prompt = await page.evaluate(
          () => document.querySelector('[data-decision]')?.getAttribute('data-decision') ?? 'none',
        )
        boxes.push({ state, prompt, box })
      }
      const rest = edges(boxes[0]?.box ?? '')
      const moved: string[] = []
      for (const { state, prompt, box } of boxes) {
        const at = edges(box)
        const sides = at.left === rest.left && at.right === rest.right && at.bottom === rest.bottom
        // A phone's bar is one box in every prompt; a dock grows upwards only, and only for a decision with answers.
        const grows = width >= 640 && at.height > rest.height && prompt !== 'Priority' && prompt !== 'none'
        if (!sides || (at.height !== rest.height && !grows)) moved.push(`state ${state} (${prompt}): ${box}`)
      }
      expect(moved, `the resting box is ${boxes[0]?.box}`).toEqual([])
      // Most of a game is spent at the resting height: the common decisions fit it.
      const resting = boxes.filter(({ box }) => edges(box).height === rest.height).length
      expect(resting).toBeGreaterThanOrEqual(Math.ceil(states * 0.8))
    })
  }

  for (const [table, width, height] of [
    ['duel', 1400, 900],
    ['four', 1920, 1080],
    ['boss', 1280, 720],
  ] as const) {
    test(`whatever its head holds: ${table} at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      const open = async (more: string): Promise<string> => {
        await page.goto(`${DEV_WEB_URL}/dev/table?${TABLES[table]}&prompt=priority&turn=you${more}`)
        await page.locator('[data-slot="primary-action"]').waitFor()
        return settled(page, more === '' ? 'the plain dock' : more)
      }
      const rest = await open('')
      for (const more of ['&takeback=1', '&fc=held', '&stops=own:main1,opp:end:keep', '&turn=left'])
        expect(await open(more), more).toBe(rest)

      // The Stops panel opens over the table and every setting in it leaves the dock where it is.
      await open('')
      await page.locator('[data-slot="stops-button"]').click()
      await expect(page.locator('[data-stops-panel]')).toBeVisible()
      expect(await settled(page, 'the panel open')).toBe(rest)
      const press = async (name: string, role: 'switch' | 'button'): Promise<void> => {
        await page.getByRole(role, { name, exact: true }).click()
        expect(await settled(page, name), name).toBe(rest)
      }
      await press('Auto-skip triggers', 'switch')
      await press('Keep stops', 'button')
      await press('Full Control: off', 'button')
      await press('Full Control: held', 'button')
      // Passing until the own turn adds the passing line to the head and takes the priority prompt away.
      await press('Pass until my turn', 'switch')
      await expect(page.locator('[data-slot="yield-indicator"]')).toBeVisible()
      await press('Pass until my turn', 'switch')
      await page.keyboard.press('Escape')
      await expect(page.locator('[data-stops-panel]')).toBeHidden()
      expect(await settled(page, 'the panel shut')).toBe(rest)
    })
  }

  test('across window sizes, and back to the box it had', async ({ page }) => {
    const sizes = [
      [1400, 900],
      [1920, 1080],
      [1280, 720],
      [1600, 1000],
      [1024, 768],
      [1400, 900],
      [1280, 720],
      [1920, 1080],
    ] as const
    await page.setViewportSize({ width: 1400, height: 900 })
    await page.goto(`${DEV_WEB_URL}/dev/table?${TABLES.four}&prompt=priority&turn=you&takeback=1`)
    await page.locator('[data-slot="primary-action"]').waitFor()
    const seen = new Map<string, string>()
    for (const [width, height] of sizes) {
      await page.setViewportSize({ width, height })
      const size = `${width}x${height}`
      const box = await settled(page, size)
      const at = edges(box)
      // The body ends at the foot of the main area and is as wide as the plan says, never wider than its widest.
      expect(at.bottom, size).toBe(height)
      expect(at.right - at.left, size).toBeGreaterThanOrEqual(288)
      expect(at.right - at.left, size).toBeLessThanOrEqual(480)
      const before = seen.get(size)
      if (before !== undefined) expect(box, `${size} again`).toBe(before)
      seen.set(size, box)
    }
  })

  // The narrow dock (288 px) and a phone's bar hold the usual priority sentences whole: nothing is cut and no button
  // has to open them, in the hand row's height.
  for (const [width, height] of [
    [1280, 720],
    [1400, 900],
    [390, 844],
  ] as const) {
    for (const prompt of ['priority', 'priority-main', 'priority-end']) {
      test(`the ${prompt} sentence reads whole at ${width}x${height}`, async ({ page }) => {
        await page.setViewportSize({ width, height })
        await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&turn=you&prompt=${prompt}`)
        await page.locator('[data-slot="primary-action"]').waitFor()
        const text = page.locator('[data-region="controls"] [data-slot="prompt-text"]')
        await expect(text).toBeVisible()
        await settled(page, 'the dock')
        const seen = await text.evaluate((words) => ({
          cut: words.scrollHeight > words.clientHeight + 1 || words.scrollWidth > words.clientWidth + 1,
          lead: [...words.querySelectorAll<HTMLElement>('[data-slot="prompt-lead"]')].map(
            (lead) => lead.getBoundingClientRect().width,
          ),
        }))
        expect(seen.cut, 'the sentence is cut').toBe(false)
        await expect(page.locator('[data-region="controls"] [data-slot="prompt-expand"]')).toHaveCount(0)
        // A sentence of one line leaves the spell answered to the strip and the button; two lines show it.
        const oneLine = height < 840 || width < 640
        for (const lead of seen.lead) expect(lead > 2, 'the spell answered shows').toBe(!oneLine)
        if (width >= 640) {
          const cell = await page.locator('[data-region="controls"]').boundingBox()
          const body = await page.locator('[data-slot="dock-body"]').boundingBox()
          expect(Math.round(body?.height ?? 0)).toBe(Math.round(cell?.height ?? -1))
        }
      })
    }
  }
})
