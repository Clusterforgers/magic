// Goal: the way, extra cost, X and modes of a hand card stand in a box at that card in every mode of the table and at 1400x900 and 1280x720: inside the window, off its card and the pass buttons, with no page scroll, and nothing of the table moves when it opens; the box itself stands still from its first frame, however early the press; on a phone they stand whole over the bar.
import { expect, test } from './test'
import { TABLE_MODES } from './openingFit'
import { DEV_WEB_URL } from './ports'

const PROMPTS = ['way-hand', 'costs-hand', 'x-hand', 'modes-hand']
const WIDE = [
  { width: 1400, height: 900 },
  { width: 1280, height: 720 },
]

for (const { name, query } of TABLE_MODES)
  test(`the box stands at its card in ${name}`, async ({ page }) => {
    // Without motion the box is where it stays from its first frame.
    await page.emulateMedia({ reducedMotion: 'reduce' })
    test.setTimeout(180_000)
    for (const size of WIDE) {
      await page.setViewportSize(size)
      for (const prompt of PROMPTS) {
        await page.goto(`${DEV_WEB_URL}/dev/table?${query}&prompt=${prompt}&bare=1`)
        const box = page.locator('[data-slot="card-box"]')
        await expect(box, `${prompt} at ${size.width}`).toBeVisible()
        // The hand settles for some frames after the page opens, and the box follows its card.
        const read = () =>
          box.evaluate((element) => {
            const place = (one: Element) => one.getBoundingClientRect()
            const under = (one: Element): number => {
              const [a, b] = [place(element), place(one)]
              const wide = Math.min(a.right, b.right) - Math.max(a.left, b.left)
              const high = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)
              return wide > 1 && high > 1 ? Math.round(wide * high) : 0
            }
            const { left, top, right, bottom } = place(element)
            const cards = [...document.querySelectorAll('[data-area="hand"] button[data-object-id]')]
            return {
              inside: left >= 0 && top >= 0 && right <= innerWidth && bottom <= innerHeight,
              overCard: under(cards.at(-1) as Element),
              scroll: document.documentElement.scrollHeight - innerHeight,
              cut: element.scrollHeight - element.clientHeight,
            }
          })
        await expect.poll(read, { message: `${prompt} at ${size.width}` }).toEqual({
          inside: true,
          overCard: 0,
          scroll: 0,
          cut: 0,
        })
      }
    }
  })

for (const { name, query } of TABLE_MODES)
  test(`the box stands still from its first frame while the card rises in ${name}`, async ({ page }) => {
    for (const size of WIDE) {
      await page.setViewportSize(size)
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}&prompt=priority-cycling&bare=1`)
      const card = page.locator('[data-area="hand"] button[aria-label^="Angel of the Ruins"]')
      await expect(card).toBeVisible()
      await page.evaluate(() => {
        const seen: string[] = []
        Object.assign(window, { seen })
        const look = (): void => {
          const box = document.querySelector('[data-slot="ability-chooser"]')
          if (box !== null)
            seen.push(
              `${box.getBoundingClientRect().x} ${(box as HTMLElement).style.getPropertyValue('--my')}`,
            )
          requestAnimationFrame(look)
        }
        look()
      })
      // The pointer comes onto the card and presses at once, before the card has risen.
      await card.click()
      await expect(page.locator('[data-slot="ability-chooser"]')).toBeVisible()
      await page.waitForTimeout(500)
      const places = await page.evaluate(() => [...new Set((window as unknown as { seen: string[] }).seen)])
      expect(places, `at ${size.width}`).toHaveLength(1)
    }
  })

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })
  for (const prompt of PROMPTS)
    test(`every answer of ${prompt} is whole and a finger wide`, async ({ page }) => {
      for (const { query } of TABLE_MODES) {
        await page.goto(`${DEV_WEB_URL}/dev/table?${query}&prompt=${prompt}&bare=1`)
        const choices = page.locator(
          '[data-slot="decision-window"] :is(button, [role="checkbox"], [role="radio"])',
        )
        await expect(choices.first()).toBeVisible()
        await expect(page.locator('[data-slot="card-box"]')).toHaveCount(0)
        const small = await choices.evaluateAll((all) =>
          all
            .map((one) => ({ words: one.textContent, box: one.getBoundingClientRect() }))
            .filter(({ box }) => box.height < 43.5 || box.left < 0 || box.right > innerWidth || box.top < 0)
            .map(({ words }) => words),
        )
        expect(small).toEqual([])
      }
    })
})
