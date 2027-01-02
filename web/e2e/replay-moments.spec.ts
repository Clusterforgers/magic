// Goal: a replay with moments keeps its time line, its moments and its controls below the table and off every card at a desk, a small laptop, a phone and a phone on its side, never scrolls the page, has 44 px press areas on touch, and nothing on it moves while a moment and then the highlights play.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const SIZES = [
  { width: 1400, height: 900, touch: false },
  { width: 1280, height: 720, touch: false },
  { width: 390, height: 844, touch: true },
  { width: 844, height: 390, touch: true },
]

for (const { width, height, touch } of SIZES)
  test(`the moments of a replay stand below the table and stay in place at ${width}x${height}`, async ({
    browser,
  }) => {
    const context = await browser.newContext({
      viewport: { width, height },
      hasTouch: touch,
      isMobile: touch,
      reducedMotion: 'reduce',
    })
    const page = await context.newPage()
    await page.goto(`${DEV_WEB_URL}/dev/replay?game=long&step=20`)
    const marks = page.locator('[data-slot="replay-mark"]')
    await expect(marks).toHaveCount(7)
    // A name too long for the seat's select ends in an ellipsis, not in half a letter.
    await expect(page.locator('select[data-slot="replay-seat"]')).toHaveCSS('text-overflow', 'ellipsis')

    const boxes = () =>
      page.evaluate(() => {
        const parts = ['replay-line', 'replay-transport', 'replay-highlights', 'replay-seat']
        return parts.map((part) => {
          const { x, y, width, height } = document
            .querySelector(`[data-slot="${part}"]`)!
            .getBoundingClientRect()
          return [part, Math.round(x), Math.round(y), Math.round(width), Math.round(height)]
        })
      })
    const covered = () =>
      page.evaluate(() => {
        const line = document.querySelector('[data-slot="replay-line"]')!.getBoundingClientRect()
        return [...document.querySelectorAll('[data-region] [data-object-id]')].filter((card) => {
          const box = card.getBoundingClientRect()
          return (
            box.right > line.left &&
            box.left < line.right &&
            box.bottom > line.top + 1 &&
            box.top < line.bottom
          )
        }).length
      })
    const before = await boxes()
    expect(await covered()).toBe(0)

    if (touch) {
      const small = await page.evaluate(() =>
        [...document.querySelectorAll('[data-slot="replay-controls"] button:not([aria-hidden])')]
          .map((one) => one.getBoundingClientRect())
          .filter((box) => box.width < 44 || box.height < 43.5)
          .map((box) => [box.width, box.height]),
      )
      expect(small).toEqual([])
    }

    await page.getByRole('button', { name: /^Ada lives at 1/ }).click()
    await expect(page.locator('[data-slot="replay-step"]')).toHaveText('277 / 471')
    await page.evaluate(() => document.querySelector('[data-slot="replay-controls"]')?.scrollTo(0, 0))
    expect(await boxes()).toEqual(before)
    await page.locator('[data-slot="replay-highlights"]').click()
    await expect(page.locator('[data-slot="replay-play"]')).toHaveAccessibleName('Pause')
    const playing = await boxes()
    // The word on the button changes; everything else keeps its place.
    expect(playing.filter(([part]) => part !== 'replay-highlights')).toEqual(
      before.filter(([part]) => part !== 'replay-highlights'),
    )
    const scroll = await page.evaluate(() => {
      const { scrollHeight, scrollWidth } = document.documentElement
      return [scrollHeight - innerHeight, scrollWidth - innerWidth]
    })
    expect(scroll).toEqual([0, 0])
    await context.close()
  })
