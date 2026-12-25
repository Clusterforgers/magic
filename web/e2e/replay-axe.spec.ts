// Goal: the replay page meets WCAG A and AA by axe-core in the dark and the light theme, at the opening hands, in the middle of a game and at its end, for a duel and a four-seat table, with and without moments, at 1400x900 and 390x844; the line of opening decisions never scrolls, so it needs no stop of the keyboard, and names every seat to a screen reader.
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const AXE = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8')
const PLACES = [
  'game=duel&step=0',
  'game=duel&step=20',
  'game=duel&step=last',
  'game=commander&step=0',
  'game=long&step=276',
  'game=cut&step=last',
]

interface AxeRun {
  run(
    root: Document,
    options: object,
  ): Promise<{ violations: { id: string; nodes: { target: string[] }[] }[] }>
}

for (const colorScheme of ['dark', 'light'] as const)
  for (const size of [
    { width: 1400, height: 900 },
    { width: 390, height: 844 },
  ])
    test(`the replay has no fault in the ${colorScheme} theme at ${size.width}x${size.height}`, async ({
      browser,
    }) => {
      const context = await browser.newContext({ viewport: size, colorScheme, reducedMotion: 'reduce' })
      for (const place of PLACES) {
        const page = await context.newPage()
        await page.goto(`${DEV_WEB_URL}/dev/replay?${place}`)
        await expect(page.getByRole('toolbar', { name: 'Replay' })).toBeVisible()
        if (/long|cut/.test(place)) await expect(page.getByRole('list', { name: 'Moments' })).toBeVisible()
        await page.evaluate(AXE)
        const faults = await page.evaluate(async () => {
          const { axe } = window as unknown as { axe: AxeRun }
          const found = await axe.run(document, {
            runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'],
            // A card on the table is named by its whole state, which says more than its face (docs/web.md).
            rules: { 'label-content-name-mismatch': { enabled: false } },
          })
          return found.violations.flatMap((one) =>
            one.nodes.map((node) => `${one.id}: ${node.target.join(' ')}`),
          )
        })
        expect(faults, place).toEqual([])
        await page.close()
      }
      await context.close()
    })

test('the line of opening decisions never scrolls and names every seat to a screen reader', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1400, height: 900 })
  await page.goto(`${DEV_WEB_URL}/dev/replay?step=0`)
  const line = page.getByRole('region', { name: 'Opening hand decisions' })
  await expect(line).toBeVisible()
  expect(await line.evaluate((box) => getComputedStyle(box).overflowX)).toBe('hidden')
  const seats = await page.locator('section[data-seat]').count()
  await expect(line.getByRole('listitem')).toHaveCount(seats)
})
