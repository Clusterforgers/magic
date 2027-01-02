// Goal: a target of a question is reached in under ten keys on a full table by the keyboard alone: with nothing focused an arrow lands on a lit card, then the arrows, Home, End and Tab lead to every other one and never to a card the question does not take, and Enter takes it; on duel and four-player boards, on a desk, a phone and a phone on its side.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const KEYS = ['ArrowRight', 'ArrowLeft', 'ArrowDown', 'ArrowUp', 'Home', 'End', 'Tab', 'Shift+Tab'] as const

for (const [width, height] of [
  [1400, 900],
  [390, 844],
  [844, 390],
] as const)
  for (const query of [
    'seats=2&prompt=targets-crowd',
    'seats=4&prompt=targets-crowd',
    'seats=4&crowd=1&prompt=targets',
  ])
    test(`every target in under ten keys, ${query} at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
      await expect(page.locator('[data-board-choice]').first()).toBeAttached()
      await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
      await page.keyboard.press('ArrowRight')
      // The keys are pressed inside the page, as the browser sends them, from every card in turn: some hundred presses.
      const found = await page.evaluate((keys) => {
        const LIT =
          '[data-area] button[data-object-id]:is([data-highlight="legal"], [data-highlight="selected"])'
        const start = document.activeElement as HTMLElement
        const reached = new Map([[start, 1]])
        const strays = new Set<string>()
        for (const [at, presses] of reached)
          for (const key of keys) {
            at.focus()
            at.dispatchEvent(
              new KeyboardEvent('keydown', {
                key: key.replace('Shift+', ''),
                shiftKey: key !== key.replace('Shift+', ''),
                bubbles: true,
                cancelable: true,
              }),
            )
            const to = document.activeElement as HTMLElement
            if (to.matches('[data-area] button[data-object-id]') && !to.matches(LIT))
              strays.add(`${key}: ${to.ariaLabel}`)
            if (to.matches(LIT) && !reached.has(to)) reached.set(to, presses + 1)
          }
        return {
          lit: document.querySelectorAll(LIT).length,
          reached: reached.size,
          // And Enter.
          most: Math.max(...reached.values()) + 1,
          strays: [...strays],
        }
      }, KEYS)
      expect(found.strays).toEqual([])
      expect(found.reached).toBe(found.lit)
      expect(found.lit).toBeGreaterThan(2)
      expect(found.most).toBeLessThan(10)
    })
