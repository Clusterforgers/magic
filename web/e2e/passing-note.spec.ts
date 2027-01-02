// Goal: on a phone the line that says why nothing is asked ("Passing for you") keeps its place while priority goes round the table: its first line starts at the same point whatever step it names, on one line or two, with a long name, a full stack or an empty board.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const STATES = [
  'seats=4&holding=1&step=upkeep',
  'seats=4&holding=1&step=declareattackers',
  'seats=4&holding=1&step=main2',
  'seats=4&holding=1&bare=1',
  'seats=4&holding=1&crowd=1',
  'seats=4&names=long&holding=1',
  'seats=2&holding=1',
]

for (const width of [360, 390])
  test(`"Passing for you" keeps its place at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 })
    const places = new Set<string>()
    const lines = new Set<number>()
    for (const state of STATES) {
      await page.goto(`${DEV_WEB_URL}/dev/table?${state}`)
      const note = page.locator('[data-slot="passing-note"]')
      await expect(note).toBeVisible()
      await page.evaluate(() => document.fonts.ready.then(() => undefined))
      const seen = await note.evaluate((words) => {
        const range = document.createRange()
        range.selectNodeContents(words)
        const rows = [...range.getClientRects()]
        return {
          x: Math.round(rows[0]?.x ?? 0),
          y: Math.round(rows[0]?.y ?? 0),
          rows: new Set(rows.map((row) => row.y)).size,
        }
      })
      places.add(`${seen.x},${seen.y}`)
      lines.add(seen.rows)
    }
    expect([...places]).toHaveLength(1)
    // The states of this size do say one line and two, or the test proves nothing.
    expect(lines.size).toBeGreaterThan(1)
  })
