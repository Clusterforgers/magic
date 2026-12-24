// Goal: the word that the table works on a long move, and the one that it was taken back, are read at a table of two and of four on a desktop and on a phone, inside the window, over none of the buttons of the open question and without moving the table.
import type { WebSocketRoute } from '@playwright/test'
import { expect, test } from './test'
import { createAndJoin, everyoneReady, reseat } from './lobby'
import { SHOTS_DIR } from './table'

const SEATS = [
  { name: 'Ada', deck: 'mono-green' },
  { name: 'Bo', deck: 'mono-red' },
  { name: 'Cy', deck: 'mono-white' },
  { name: 'Di', deck: 'mono-green' },
]
const SIZES = [
  { width: 1400, height: 900 },
  { width: 390, height: 844 },
]

for (const seats of [2, 4]) {
  test(`a long move is told to a table of ${seats}`, async ({ browser }) => {
    test.setTimeout(120_000)
    const players = await createAndJoin(browser, SEATS.slice(0, seats))
    const ada = players[0]
    if (ada === undefined) throw new Error('a seat expected')
    await everyoneReady(players)
    let table: WebSocketRoute | undefined
    // The server's own messages pass; the test adds what a server says that works for long.
    await ada.context.routeWebSocket(/.*/, (page) => {
      page.connectToServer()
      table = page
    })
    for (const size of SIZES) {
      await reseat(ada, size)
      const { page } = ada
      const keep = page.getByRole('button', { name: 'Keep', exact: true })
      await expect(keep).toBeVisible()
      const before = await keep.boundingBox()
      const notice = page.locator('[data-slot="working-notice"]')
      for (const [stage, words] of [
        ['Started', 'The table is working on a long move'],
        ['GaveUp', 'it was taken back'],
      ] as const) {
        table?.send(JSON.stringify({ type: 'Working', stage }))
        await expect(notice).toContainText(words)
        const box = await notice.boundingBox()
        if (box === null) throw new Error('the notice has no box')
        expect(box.x).toBeGreaterThanOrEqual(0)
        expect(box.x + box.width).toBeLessThanOrEqual(size.width)
        expect(await keep.boundingBox()).toEqual(before)
        await keep.click({ trial: true })
        if (SHOTS_DIR !== undefined)
          await page.screenshot({ path: `${SHOTS_DIR}/long-move-${seats}-${size.width}-${stage}.png` })
      }
      table?.send(JSON.stringify({ type: 'Working', stage: 'Done' }))
      await expect(notice).toHaveCount(0)
    }
    expect(ada.errors, "Ada's page errors").toEqual([])
  })
}
