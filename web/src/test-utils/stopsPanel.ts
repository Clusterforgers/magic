/** Opens the Stops panel of the controls dock, where the stops' controls, Full Control and the auto-passes live. */
import { act, screen } from '@testing-library/react'
import { renderTable } from './tableHarness'

/** Presses the dock's "Stops" button unless its panel is open already, and gives the panel. */
export async function openStops(): Promise<HTMLElement> {
  const button = document.querySelector<HTMLElement>('[data-slot="stops-button"]')
  if (button === null) throw new Error('the page has no Stops button')
  if (button.getAttribute('aria-expanded') !== 'true') await act(async () => button.click())
  return screen.findByRole('dialog', { name: 'Stops and Full Control' })
}

/** `renderTable` with the Stops panel open, for tests of what lives in it; a table whose seat has no stops stays as it is. */
export async function renderTableWithStops(
  ...args: Parameters<typeof renderTable>
): Promise<ReturnType<typeof renderTable>> {
  const table = renderTable(...args)
  if (document.querySelector('[data-slot="stops-button"]') !== null) await openStops()
  return table
}
