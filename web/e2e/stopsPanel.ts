import type { Page } from '@playwright/test'

/**
 * Opens the Stops panel of the controls dock unless it is open: the stops' side and Keep, Full Control and the
 * auto-passes live there. A press outside it or Escape shuts it again, so a spec opens it before each use.
 */
export async function openStops(page: Page): Promise<void> {
  const button = page.locator('[data-slot="stops-button"]:visible').first()
  await button.waitFor()
  if ((await button.getAttribute('aria-expanded')) !== 'true') await button.click()
  await page.locator('[data-stops-panel]').waitFor()
}
