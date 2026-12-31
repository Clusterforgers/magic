// Goal: the answers of an attack stand in one place however many creatures attack and however many players there are to attack: "No attack" is never where "Attack" was a press ago; from one attacker to the next it, "Clear" and the panel's top edge stay where they are.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

interface Spot {
  left: number
  right: number
  top: number
}

for (const [width, height] of [
  [1400, 900],
  [1180, 820],
  [844, 390],
  [390, 844],
] as const)
  for (const who of ['one player', 'several'])
    test(`the attack buttons keep their place at ${width}x${height} with ${who} to attack`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&prompt=attack&turn=you&step=declareattackers`)
      const spot = (answer: 'main' | 'other'): Promise<Spot> =>
        page.locator(`[data-answers="${answer}"]`).evaluate((button) => {
          const { left, right, top } = button.getBoundingClientRect()
          return { left, right, top }
        })
      await expect(page.locator('[data-answers="main"]')).toBeVisible()
      // With one player to attack there is no list of whom to attack: every scene has a planeswalker, so it is taken out.
      if (who === 'one player')
        await page
          .locator('[data-slot="native-select-wrapper"], [data-slot="attack-at"]')
          .first()
          .evaluate((list: HTMLElement) => {
            list.dataset['slot'] = 'gone'
            list.style.display = 'none'
          })
      const box = (selector: string): Promise<Spot> =>
        page
          .locator(selector)
          .first()
          .evaluate((element) => {
            const { left, right, top } = element.getBoundingClientRect()
            return { left, right, top }
          })
      const seen: { main: Spot; none: Spot; clear: Spot; panel: Spot }[] = []
      const read = async (): Promise<void> =>
        void seen.push({
          main: await spot('main'),
          none: await spot('other'),
          clear: await box('[data-slot="attack-clear"]'),
          panel: await box('[data-slot="decision-line"]'),
        })
      await read()
      const chosen = page.locator('[data-area="own"] button[data-highlight="selected"]')
      for (const count of [1, 2]) {
        await page
          .locator('[data-area="own"] button[data-highlight="legal"]:not([data-stack])')
          .first()
          .dispatchEvent('click')
        await expect(chosen).toHaveCount(count, { timeout: 5000 })
        await read()
      }
      const [first] = seen
      for (const now of seen) {
        expect(now.none.right, JSON.stringify(seen)).toBeLessThanOrEqual(now.main.left)
        expect(now.none.top).toBeCloseTo(now.main.top, 0)
        expect(now.main.right).toBeCloseTo(first?.main.right ?? NaN, 0)
        expect(now.main.top).toBeCloseTo(first?.main.top ?? NaN, 0)
      }
      const [, one, two] = seen
      expect(two?.none, 'No attack stands still').toEqual(one?.none)
      expect(two?.clear, 'Clear stands still').toEqual(one?.clear)
      expect(two?.panel.top, 'the panel keeps its height').toBeCloseTo(one?.panel.top ?? NaN, 0)
    })
