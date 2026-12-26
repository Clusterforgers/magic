// Goal: the Full Control menu's settings and the Auto-skip triggers switch a player turns on stay on in their next game in the same browser: Full Control held, end turn by hand, every auto choice and the sounds, as the new game's server holds them.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { createAndJoin, everyoneReady } from './lobby'
import type { Player } from './lobby'
import { openStops } from './stopsPanel'

const fullControl = (page: Page, state: string) =>
  page.getByRole('button', { name: `Full Control: ${state}` })
const openMenu = async (page: Page) => {
  await openStops(page)
  await page.getByRole('button', { name: 'Full Control options' }).click()
}
const item = (page: Page, name: string) => page.getByRole('menuitemcheckbox', { name, exact: true })
const autoSkip = (page: Page) => page.getByRole('switch', { name: 'Auto-skip triggers' })

/** The menu's switches this spec turns on, each kept by the server or this browser. */
const TOGGLED = [
  'End my turn by hand',
  'Order my triggers by timestamp',
  'Assign combat damage for me',
  'Stop where my permanents can act',
  'Always pay for me',
] as const

async function startGame(players: Player[]): Promise<void> {
  await everyoneReady(players)
  for (const { page } of players) {
    await openStops(page)
    await expect(fullControl(page, 'off').or(fullControl(page, 'held'))).toBeVisible()
  }
}

/** One of the choices under Sounds in the table menu. */
const sounds = (page: Page, name: string) =>
  page.getByRole('group', { name: 'Sounds' }).getByRole('button', { name, exact: true })

test('the Full Control settings and Auto-skip triggers carry into the next game', async ({ browser }) => {
  test.setTimeout(3 * 60_000)
  const first = await createAndJoin(browser, [
    { name: 'Ada', deck: 'mono-green' },
    { name: 'Bo', deck: 'mono-red' },
  ])
  const [ada] = first
  if (ada === undefined) throw new Error('two players expected')
  let second: Player[] = []
  try {
    await startGame(first)
    const page = ada.page
    for (const name of TOGGLED) {
      await openMenu(page)
      await expect(item(page, name)).toHaveAttribute('aria-checked', 'false')
      await item(page, name).click()
      // The switch shows the server's word, so it is on once the server holds it.
      if ((await item(page, name).count()) === 0) await openMenu(page)
      await expect(item(page, name)).toHaveAttribute('aria-checked', 'true')
      await page.keyboard.press('Escape')
    }
    await page.getByRole('button', { name: 'Table menu' }).click()
    await sounds(page, 'Off').click()
    await expect(sounds(page, 'Off')).toHaveAttribute('aria-pressed', 'true')
    await page.keyboard.press('Escape')
    await openMenu(page)
    await page.getByRole('menuitemradio', { name: /^Held until I turn it off/ }).click()
    await openStops(page)
    await expect(fullControl(page, 'held')).toHaveAttribute('aria-pressed', 'true')
    await openStops(page)
    await autoSkip(page).click()
    await expect(autoSkip(page)).toBeChecked()

    // A new game in the same browser, with a new opponent: every choice is back without touching anything.
    second = await createAndJoin(
      browser,
      [
        { name: 'Ada', deck: 'mono-green' },
        { name: 'Cy', deck: 'mono-red' },
      ],
      ada.context,
    )
    const next = second[0]?.page
    if (next === undefined) throw new Error('two players expected')
    await startGame(second)
    await expect(fullControl(next, 'held')).toHaveAttribute('aria-pressed', 'true')
    await expect(autoSkip(next)).toBeChecked()
    await openMenu(next)
    for (const name of TOGGLED) await expect(item(next, name)).toHaveAttribute('aria-checked', 'true')
    await next.keyboard.press('Escape')
    await next.getByRole('button', { name: 'Table menu' }).click()
    await expect(sounds(next, 'Off')).toHaveAttribute('aria-pressed', 'true')
    await next.keyboard.press('Escape')

    // Turning Full Control off is kept too: a reload of the new game leaves it off.
    await openStops(next)
    await fullControl(next, 'held').click()
    await expect(fullControl(next, 'off')).toHaveAttribute('aria-pressed', 'false')
    await next.reload()
    await openStops(next)
    await expect(fullControl(next, 'off')).toHaveAttribute('aria-pressed', 'false')

    for (const player of [...first, ...second])
      expect(player.errors, `${player.name}'s page errors`).toEqual([])
  } finally {
    await Promise.all([...first, ...second.slice(1)].map(({ context }) => context.close()))
  }
})
