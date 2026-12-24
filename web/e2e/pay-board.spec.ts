// Goal: a payment takes a mana source pressed on the board at once, the moment the prompt is drawn (a basic land, a land of any colour, a land of two colours, Sol Ring and a Signet), so the card reads pressed, a source of several kinds lights its row and the circles fill; "Pay for me" lays out the game's payment for a Confirm, and pays at once with "Always pay for me" on; in a duel and at four seats, at 1400x900 and on a phone (390x844, the detail in the sheet); a Gilded Lotus of five three-pip options is offered when it overpays and keeps its name and buttons inside its row at 1366 and 390.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { DEV_WEB_URL } from './ports'

/** The viewer's card on the board whose spoken name starts with `name`. */
const onBoard = (page: Page, name: string) =>
  page
    .locator(
      `section[aria-label$="'s battlefield"] button[data-object-id][data-highlight][aria-label^="${name},"]`,
    )
    .first()

const meter = (page: Page) => page.locator('[data-slot="pay-meter"]').first()

/** A press, then the colour asked for in the lit row when the source makes more than one kind. */
async function press(page: Page, name: string, colour?: string): Promise<void> {
  // A real pointer press on the card, at once: no wait for the table to settle first.
  await onBoard(page, name).click({ position: { x: 10, y: 6 } })
  if (colour !== undefined) {
    const lit = page.locator('[data-slot="pay-source-row"][data-lit]')
    await lit.getByRole('button', { name: `Add ${colour} mana` }).click()
  }
  await expect(onBoard(page, name)).toHaveAttribute('aria-pressed', 'true')
}

const SOURCES: readonly [string, string | undefined, string][] = [
  ['Command Tower', 'green', '1 of 4 paid'],
  ['Azorius Chancery', undefined, '2 of 4 paid'],
]

for (const [width, height] of [
  [1400, 900],
  [390, 844],
] as const) {
  for (const seats of [2, 4]) {
    test.describe(`a payment at ${seats} seats, ${width}x${height}`, () => {
      test.use({ viewport: { width, height } })

      test.beforeEach(async ({ page }) => {
        await page.goto(`${DEV_WEB_URL}/dev/table?seats=${seats}&prompt=pay-sources`)
        await meter(page).waitFor({ state: 'attached' })
        // The payment opens laid out; by hand starts from nothing.
        await page.getByRole('button', { name: 'Clear, to pay by hand' }).click()
      })

      test('takes a basic land pressed on the board at once, and gives it back on a second press', async ({
        page,
      }) => {
        const basic = page
          .locator(
            `section[aria-label$="'s battlefield"] button[data-highlight="legal"][aria-label*="Basic Land"]`,
          )
          .first()
        const id = await basic.getAttribute('data-object-id')
        const card = page.locator(`button[data-object-id="${id}"]`)
        await card.click({ position: { x: 10, y: 6 } })
        await expect(card).toHaveAttribute('aria-pressed', 'true')
        await expect(meter(page)).toHaveAttribute('aria-label', '1 of 4 paid')
        await card.click({ position: { x: 10, y: 6 } })
        await expect(card).toHaveAttribute('aria-pressed', 'false')
        await expect(meter(page)).toHaveAttribute('aria-label', '0 of 4 paid')
      })

      for (const [name, colour, paid] of SOURCES) {
        test(`takes ${name} pressed on the board`, async ({ page }) => {
          await press(page, name, colour)
          await expect(meter(page)).toHaveAttribute('aria-label', paid)
        })
      }

      test('takes Sol Ring, then a Signet whose cost it pays', async ({ page }) => {
        await press(page, 'Sol Ring')
        await press(page, 'Orzhov Signet')
        await expect(page.locator('[data-slot="pay-source-row"][data-used]')).toHaveCount(2)
      })

      test('the game payment is laid out on the board and in the band from the start and again with "Pay for me", and Confirm pays it', async ({
        page,
      }) => {
        await page.getByRole('button', { name: 'Pay for me', exact: true }).click()
        // Nothing is paid yet: the sources read pressed, the circles fill and the decision waits for Confirm.
        await expect(meter(page)).toHaveAttribute('aria-label', '4 of 4 paid')
        await expect(page.locator('[data-slot="pay-note"]').first()).toContainText('Pays ')
        await expect(
          page
            .locator(`section[aria-label$="'s battlefield"] button[data-object-id][aria-pressed="true"]`)
            .first(),
        ).toBeVisible()
        await expect(page.locator('[data-decision="PayMana"]').first()).toBeAttached()
        const confirm = page.getByRole('button', { name: 'Confirm payment' })
        await expect(confirm).toBeFocused()
        await page.screenshot({ path: `test-results/pay-proposed-${seats}-${width}.png` })
        await confirm.click()
        await expect(page.locator('[data-decision]')).toHaveCount(0)
      })

      test('with "Always pay for me" on, "Pay for me" pays at once', async ({ page }) => {
        // The Full Control menu sits in the stops row, or behind the Stops button where the row does not fit; the keys
        // reach them where a phone's decision sheet lies over them.
        const stops = page.locator('[data-slot="stops-button"]:visible')
        if ((await stops.count()) > 0) await stops.first().press('Enter')
        await page.locator('[data-slot="full-control-menu"]:visible').first().press('Enter')
        await page.locator('[data-slot="auto-pay"]').press('Enter')
        await expect(page.locator('[data-slot="auto-pay"]')).toHaveAttribute('aria-checked', 'true')
        // Escape closes the menu and the Stops popover, not the payment.
        await page.keyboard.press('Escape')
        if ((await stops.count()) > 0) await page.keyboard.press('Escape')
        await expect(page.locator('[data-decision="PayMana"]').first()).toBeAttached()
        await page.getByRole('button', { name: 'Pay for me', exact: true }).click()
        await expect(page.locator('[data-decision]')).toHaveCount(0)
      })
    })
  }
}

// A source of many options of several pips (a Gilded Lotus) keeps its name and buttons inside its row, overpaying or not.
for (const [width, height] of [
  [1366, 768],
  [390, 844],
] as const) {
  for (const prompt of ['pay-lotus', 'pay-lotus-six']) {
    test(`every pay row holds its children, ${prompt} at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?seats=2&prompt=${prompt}`)
      // The payment is laid out; Clear offers every source again.
      await page.getByRole('button', { name: 'Clear, to pay by hand' }).click()
      const lotus = page.locator('[data-slot="pay-source-row"]', { hasText: 'Gilded Lotus' })
      await expect(lotus).toBeAttached()
      await expect(lotus.locator('[data-slot="row-name"]')).toHaveText('Gilded Lotus')
      // Overpaying is offered: the surplus of a source of several mana floats.
      await expect(lotus.locator('[data-slot="pay-tap"][aria-disabled="false"]')).toHaveCount(5)
      const spills = await page.locator('[data-slot="pay-source-row"]').evaluateAll((rows) =>
        rows.flatMap((row) => {
          const box = row.getBoundingClientRect()
          const out = [...row.querySelectorAll('*')].filter((child) => {
            const inner = child.getBoundingClientRect()
            if (inner.width === 0 && inner.height === 0) return false
            return (
              inner.left < box.left - 0.5 ||
              inner.right > box.right + 0.5 ||
              inner.top < box.top - 0.5 ||
              inner.bottom > box.bottom + 0.5
            )
          })
          const name = row.querySelector('[data-slot="row-name"]')
          const squeezed = name !== null && name.getBoundingClientRect().width < 48
          return out.length > 0 || squeezed ? [`${row.textContent ?? ''}: ${out.length} out`] : []
        }),
      )
      expect(spills).toEqual([])
    })
  }
}
