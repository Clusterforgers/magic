// Goal: on a phone no control of the table's top bar leaves the window or is cut, whatever stands in the bar: at 390, 375 and 360 px, with day, night or neither, no lasting rule up to twelve, a count of unread chat on the panel button, a long name, your turn or another's, and house rules (which move into the chip's list where both stand), the Help, panel and menu buttons and the chip of what is in effect are whole and 44 px each way, none lies over another, "Your turn" reads whole, and the phase pill of a boss fight beside a long name pushes none of them out.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

test.use({ hasTouch: true, isMobile: true })

const SKIES = ['', 'day', 'night']
const LASTING = [0, 1, 12]
/** What the bar holds besides: the least, then a count of unread chat on the panel button, long names, house rules, and people who watch. */
const CROWDS = ['', '&crowd=1&names=long&talk=room.long', '&rules=1', '&watched=2']

/** What is wrong with the bar as the page stands. */
async function barFaults(page: Page, chip: boolean, count: boolean): Promise<string[]> {
  return page.evaluate(
    ({ chip, count }) => {
      const faults: string[] = []
      const bar = document.querySelector<HTMLElement>('[data-region="bar"]')
      if (bar === null) return ['no bar']
      const inside = bar.getBoundingClientRect()
      const wide = document.documentElement.clientWidth
      const parts = [...bar.children]
        .filter(
          (part): part is HTMLElement => part instanceof HTMLElement && !part.classList.contains('sr-only'),
        )
        .filter((part) => part.dataset.slot !== 'turn-banner-room' && part.dataset.slot !== 'turn-banner')
        .filter((part) => part.getBoundingClientRect().width > 1)
      const named = (part: HTMLElement) =>
        part.getAttribute('aria-label') ?? part.dataset.slot ?? part.tagName
      const controls = parts.filter((part) => part.tagName === 'BUTTON')
      const wanted = 3 + (chip ? 1 : 0)
      if (controls.length < wanted) faults.push(`${controls.length} of ${wanted} buttons`)
      for (const part of parts) {
        const at = part.getBoundingClientRect()
        if (at.left < 0 || at.right > wide) faults.push(`${named(part)} ends at ${at.right} of ${wide}`)
        // The phase pill is a mark that opens its words; the buttons are what a finger has to hit.
        if (
          part.tagName === 'BUTTON' &&
          !part.getAttribute('aria-label')?.startsWith('Phase ') &&
          (at.width < 44 || at.height < 44 || at.top < 0 || at.bottom > inside.bottom)
        )
          faults.push(`${named(part)} is ${at.width}x${at.height} from ${at.top}`)
      }
      for (const [index, part] of parts.entries()) {
        const next = parts[index + 1]?.getBoundingClientRect()
        const at = part.getBoundingClientRect()
        if (next !== undefined && at.right > next.left + 0.5) faults.push(`${named(part)} lies over the next`)
      }
      for (const button of controls)
        if (button.scrollWidth > button.clientWidth + 1) faults.push(`${named(button)} is cut inside`)
      if (count && !/^\d+$/.test(bar.querySelector('[data-slot="side-count"]')?.textContent ?? ''))
        faults.push('no count')
      const who = bar.querySelector<HTMLElement>('[data-slot="turn-who"]')
      if (who === null || who.clientWidth < 40) faults.push(`whose turn has ${who?.clientWidth ?? 0} px`)
      if (who?.textContent.trim() === 'Your turn' && who.scrollWidth > who.clientWidth + 1)
        faults.push('"Your turn" is cut')
      return faults
    },
    { chip, count },
  )
}

for (const crowd of CROWDS)
  for (const turn of ['&turn=you', ''])
    for (const sky of SKIES)
      test(`the top bar of a phone keeps every button (${turn || "another's turn"}${crowd}${sky && ` ${sky}`})`, async ({
        page,
      }) => {
        test.setTimeout(60_000)
        const broken: string[] = []
        for (const lasting of LASTING) {
          const standing = `${sky}${lasting === 0 ? '' : lasting}`
          await page.setViewportSize({ width: 390, height: 844 })
          await page.goto(
            `${DEV_WEB_URL}/dev/table?seats=2${turn}${crowd}${standing === '' ? '' : `&standing=${standing}`}`,
          )
          await page.locator('[data-region="bar"] [data-slot="turn-who"]').waitFor()
          // The route's Effects button stands in the bar's tool slot, which is empty and hidden in a game.
          await page.addStyleTag({ content: '[data-slot="bar-tools"] { display: none !important; }' })
          const chip = page.locator('[data-slot="table-standing"]')
          await expect(chip).toHaveCount(standing === '' ? 0 : 1)
          for (const width of [390, 375, 360]) {
            await page.setViewportSize({ width, height: 844 })
            const faults = await barFaults(page, standing !== '', crowd.includes('crowd'))
            if (faults.length > 0) broken.push(`${width} "${standing}": ${faults.join('; ')}`)
          }
        }
        expect(broken).toEqual([])
      })

test('the top bar of a phone keeps every button in a boss fight, beside the phase pill', async ({ page }) => {
  const broken: string[] = []
  for (const look of ['turn=you', 'step=declareblockers', 'names=long', 'names=long&standing=night2']) {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&boss=1&${look}`)
    await page.locator('[data-region="bar"] [data-slot="turn-who"]').waitFor()
    await page.addStyleTag({ content: '[data-slot="bar-tools"] { display: none !important; }' })
    for (const width of [390, 375, 360]) {
      await page.setViewportSize({ width, height: 844 })
      const faults = await barFaults(page, look.includes('standing'), false)
      if (faults.length > 0) broken.push(`${width} ${look}: ${faults.join('; ')}`)
    }
  }
  expect(broken).toEqual([])
})

test('the list of what is in effect tells the house rules on a phone, and only there', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&rules=1&standing=night2`)
  const rules = page.locator('[data-slot="standing-rules"]')
  await page.locator('[data-slot="table-standing"]').tap()
  await expect(rules).toBeVisible()
  await expect(page.locator('[data-slot="table-rules"]')).toBeHidden()
  await page.setViewportSize({ width: 1024, height: 800 })
  await expect(page.locator('[data-slot="table-rules"]')).toBeVisible()
  await expect(rules).toBeHidden()
})
