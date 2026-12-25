// Goal: what people say and show while the chat is closed stands on names and in free places alone: over no card, button, pile, life total or question, and nothing on the table moves for it, at every kind of table and at every size.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const TABLES = {
  duel: 'board=duel',
  four: 'seats=4',
  crowded: 'seats=4&permanents=16',
  boss: 'seats=4&boss=1&permanents=16',
  teams: 'teams=two_headed_giant',
  question: 'seats=4&prompt=targets',
} as const
const SIZES = [
  [1400, 900],
  [1280, 720],
  [390, 844],
] as const

for (const [table, query] of Object.entries(TABLES)) {
  for (const [width, height] of SIZES) {
    test(`the talk covers and moves nothing at the ${table} table at ${width}x${height}`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}&talk=say.call.burst`)
      await expect(page.locator('header[data-region="bar"]')).toBeVisible()
      const places = () =>
        page.evaluate(() =>
          [
            ...document.querySelectorAll('[data-region], [data-object-id], [data-seat], [data-seat-tile]'),
          ].map((each) => {
            const { left, top, width: wide, height: high } = each.getBoundingClientRect()
            return [left, top, wide, high].map(Math.round)
          }),
        )
      await page.waitForTimeout(700)
      const before = await places()
      await expect(page.locator('[data-slot="talk-bubble"]').first()).toBeVisible()
      await expect(page.locator('[data-slot="table-reaction"]').first()).toBeAttached()
      const covered = await page.evaluate(() => {
        const out: string[] = []
        // What a scrolling board has cut off is not in sight; a press goes through a bubble to "Enlarge" under it.
        const inSight = (each: Element, x: number, y: number) =>
          document.elementsFromPoint(x, y).some((at) => each.contains(at))
        const boxes = [
          ...document.querySelectorAll('[data-slot="talk-bubble"], [data-slot="table-reaction"]'),
        ].map((each) => ({ name: each.textContent, box: each.getBoundingClientRect() }))
        const kept = document.querySelectorAll(
          'section[aria-label="Game table"] :is([data-object-id], [data-zone], [data-slot="life"], [data-region="controls"], button:not([data-seat-tile], [aria-label^="Enlarge"]))',
        )
        for (const each of kept) {
          const spell = each.closest('[data-region="shared"]')
          // A reaction stands on the picture of its spell, whose name stays free.
          if (spell !== null || each.closest('[data-slot="talk-layer"]') !== null) continue
          const box = each.getBoundingClientRect()
          if (box.width === 0) continue
          for (const { name, box: over } of boxes) {
            const wide = Math.min(box.right, over.right) - Math.max(box.left, over.left)
            const high = Math.min(box.bottom, over.bottom) - Math.max(box.top, over.top)
            const x = Math.max(box.left, over.left) + wide / 2
            const y = Math.max(box.top, over.top) + high / 2
            if (wide > 1 && high > 1 && inSight(each, x, y))
              out.push(`"${name}" over ${each.getAttribute('aria-label') ?? each.textContent?.slice(0, 40)}`)
          }
        }
        return out
      })
      expect(covered).toEqual([])
      const after = await places()
      expect(after.length).toBe(before.length)
      // A card that is still settling breathes by a pixel or two; what moves for a line moves by more.
      const moved = after.filter((box, at) =>
        box.some((side, n) => Math.abs(side - (before[at]?.[n] ?? 0)) > 3),
      )
      expect(moved).toEqual([])
    })
  }
}
