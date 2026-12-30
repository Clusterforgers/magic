// Goal: on a phone the bar shows a question nine equal triggers ask whole, whatever the length of the question: its first line, the words, "All 9 the same" beside "One by one" and the answers stand inside the bar, one below the other, and each of the two is pressed over 44 px of height.
import { readFileSync } from 'node:fs'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

test.use({ hasTouch: true, isMobile: true })

const RECORD = JSON.parse(readFileSync(new URL('./fixtures/same-ask.json', import.meta.url), 'utf8')) as {
  asking: { question: string }
}
const QUESTIONS = [
  'Draw a card?',
  'Put a +1/+1 counter on Smoke Creature 11, then draw a card?',
  'Search your library for a basic land card, put it onto the battlefield tapped, then shuffle?',
]

for (const width of [390, 360])
  test(`the bar holds the question of equal triggers at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 })
    await page.goto(`${DEV_WEB_URL}/dev/asks`)
    await expect(page.locator('html')).toHaveAttribute('data-asks', 'ready')
    for (const [id, question] of QUESTIONS.entries()) {
      const record = { ...RECORD, asking: { ...RECORD.asking, question } }
      await page.evaluate((detail) => document.dispatchEvent(new CustomEvent('dev-ask', { detail })), {
        id: id + 1,
        record,
      })
      const line = page.locator(`[data-slot="decision-line"][data-decision-id="${id + 1}"][data-home="bar"]`)
      await expect(line.getByRole('radio')).toHaveCount(2)
      await expect
        .poll(() =>
          line.evaluate((bar) => {
            const faults: string[] = []
            const inside = bar.getBoundingClientRect()
            const box = (slot: string) => bar.querySelector(`[data-slot="${slot}"]`)?.getBoundingClientRect()
            let above = inside.top
            for (const slot of ['prompt-asker', 'prompt-sentence', 'same-answer', 'prompt-actions']) {
              const at = box(slot)
              if (at === undefined || at.height === 0) faults.push(`no ${slot}`)
              else {
                if (at.top < above - 0.5) faults.push(`${slot} from ${at.top}, above it ends at ${above}`)
                above = at.bottom
              }
            }
            if (above > inside.bottom + 0.5) faults.push(`ends at ${above} of ${inside.bottom}`)
            for (const radio of bar.querySelectorAll<HTMLElement>('[role="radio"]')) {
              const press = Number.parseFloat(getComputedStyle(radio, '::before').height)
              if (press < 44) faults.push(`${radio.textContent} is pressed over ${press} px`)
            }
            return faults
          }),
        )
        .toEqual([])
    }
  })
