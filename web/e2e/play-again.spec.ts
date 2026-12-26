// Goal: on a real server two guests who finished a game meet at the same table again: the one who presses first sees who is missing, the other hears of it on the end screen, on the front page and in the look back at the table, is not moved by it, and comes in with one press that starts the game on the same decks; the one who wants another deck comes in without Ready.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { createAndJoin, everyoneReady } from './lobby'
import type { Player } from './lobby'

const opening = (page: Page) => page.getByRole('heading', { name: 'Opening hands' })
const words = (page: Page) => page.locator('[data-slot="again-words"]')

/** Both keep, then `loser` concedes; every page ends on the result. */
async function finish(players: readonly Player[], loser: Player): Promise<void> {
  for (const { page } of players) await page.getByRole('button', { name: 'Keep', exact: true }).click()
  await expect(opening(loser.page)).toHaveCount(0)
  await loser.page.getByRole('button', { name: 'Table menu' }).click()
  await loser.page.getByRole('button', { name: 'Concede' }).click()
  await loser.page.getByRole('alertdialog').getByRole('button', { name: 'Concede' }).click()
  for (const { page } of players) await expect(page.locator('#over-title')).toBeVisible()
}

for (const [size, viewport] of [
  ['a desk', { width: 1400, height: 900 }],
  ['a phone', { width: 390, height: 844 }],
] as const) {
  test(`two guests play three games in a row on ${size}`, async ({ browser }) => {
    test.setTimeout(90_000)
    const players = await createAndJoin(
      browser,
      [
        { name: 'Ada', deck: 'mono-green' },
        { name: 'Bo', deck: 'mono-red' },
      ],
      undefined,
      viewport,
    )
    const [ada, bo] = players as [Player, Player]
    try {
      await everyoneReady(players)
      await finish(players, bo)
      const first = bo.page.url()

      // Bo presses first and is the host now; the lobby says who is missing.
      await bo.page.getByRole('button', { name: 'Play again' }).click()
      await expect(bo.page.getByRole('heading', { name: 'Waiting for players' })).toBeVisible()
      await expect(bo.page.getByRole('button', { name: 'Not ready', exact: true })).toBeVisible()
      await expect(bo.page.locator('[data-slot="lobby-summary"]')).toContainText('waiting for Ada to join')
      expect(bo.page.url()).not.toBe(first)

      // Ada hears of it where she is and stays there.
      await expect(words(ada.page)).toHaveText('Bo is waiting for you.')
      await ada.page.getByRole('link', { name: 'Back to Play' }).click()
      await expect(ada.page.getByRole('heading', { level: 1, name: 'Play' })).toBeVisible()
      await ada.page.getByRole('button', { name: 'Play again: Bo waiting' }).click()
      for (const { page } of players) await expect(opening(page)).toBeVisible()
      await finish(players, ada)

      // Third game: one wants another deck and is not ready by coming in.
      await ada.page.getByRole('button', { name: 'Another deck' }).click()
      await expect(ada.page.getByRole('button', { name: 'Ready', exact: true })).toBeVisible()
      await expect(words(bo.page)).toHaveText('Ada is waiting for you.')
      await bo.page.getByRole('button', { name: 'Look at the table and log' }).click()
      await bo.page.getByRole('button', { name: 'Play again: Ada waiting' }).click()
      await expect(ada.page.locator('[data-slot="lobby-summary"]')).toContainText('1 of 2 ready')
      await expect(opening(ada.page)).toHaveCount(0)
      await ada.page.getByRole('button', { name: 'Ready', exact: true }).click()
      for (const { page } of players) await expect(opening(page)).toBeVisible()
      for (const { errors } of players) expect(errors).toEqual([])
    } finally {
      for (const { context } of players) await context.close()
    }
  })
}
