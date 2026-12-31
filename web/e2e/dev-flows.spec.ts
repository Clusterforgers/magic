/**
 * Goal: every named flow of `/dev/deal` is played to its end with presses alone, so no kind of question is left without a
 * way to answer it on the page. Needs `E2E_DEAL=1`, which starts the dev table server.
 */
import { readFileSync } from 'node:fs'
import { playAlong, playFlow, watchTable } from './flowPlayer'
import { DEAL, DEAL_DOOR_URL, DEAL_WEB_URL } from './ports'
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import type { Watched } from './flowPlayer'

const flows = JSON.parse(
  readFileSync(new URL('../../crates/mtg-server/examples/dev_table/flows.json', import.meta.url), 'utf8'),
) as { id: string; play: string; table: { seats: { by?: string }[] } }[]

/** Every third flow is played on a phone, in turn upright and on its side. */
const sizeOf = (at: number) =>
  at % 3 !== 2
    ? { viewport: { width: 1400, height: 900 }, hasTouch: false }
    : { viewport: at % 2 === 0 ? { width: 390, height: 844 } : { width: 844, height: 390 }, hasTouch: true }

test.describe.configure({ mode: 'parallel' })
test.skip(!DEAL, 'needs the dev table server (E2E_DEAL=1)')

for (const [at, flow] of flows.entries()) {
  const size = sizeOf(at)
  test.describe(() => {
    test.use({ ...size, isMobile: size.hasTouch })
    test(`${flow.id}: ${flow.play}`, async ({ page, context, request }) => {
      const dealt = await request.post(`${DEAL_DOOR_URL}/dev-table`, { data: { flow: flow.id } })
      const { game, seats } = (await dealt.json()) as {
        game: string
        seats: { seat: number; token: string }[]
      }
      const sit = async (at: Page, seat: number): Promise<Watched> => {
        await at.addInitScript(() => localStorage.setItem('table-tour', 'seen'))
        const watched = watchTable(at)
        const token = seats.find((held) => held.seat === seat)?.token ?? ''
        await at.goto(`${DEAL_WEB_URL}/game/${game}#seat=${seat}&token=${token}`)
        return watched
      }
      // The flow is tried from the first seat; another person plays what it answers to.
      let over = false
      const others = flow.table.seats.flatMap(({ by }, seat) => (seat > 0 && by === 'person' ? [seat] : []))
      const along = others.map(async (seat) => {
        const other = await context.newPage()
        await playAlong(other, await sit(other, seat), size.hasTouch, () => over)
      })
      const watched = await sit(page, 0)
      const { answers, stuck } = await playFlow(page, watched, size.hasTouch)
      over = true
      await Promise.all(along)
      if (process.env.E2E_TRAIL === '1') console.log(`${flow.id}\n  ${answers.join('\n  ')}`)
      expect(stuck, answers.join('\n')).toBeNull()
      expect(watched.refused, answers.join('\n')).toEqual([])
      expect(answers.length).toBeGreaterThan(0)
    })
  })
}
