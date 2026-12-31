// Goal: in a real two-seat game of two white-blue decks the seats walk a counterspell, a combat trick and a sacrifice by hand, and each step's prompt, stack chips and log lines read right in both seats, the hidden card named only to its owner.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { createAndJoin, everyoneReady } from './lobby'
import type { Player } from './lobby'
import { apply, logOf, openRow } from './manual'

const releaseFocus = (page: Page) =>
  page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())

/** The sentence of the seat's prompt. */
const sentence = (player: Player) => player.page.locator('[data-decision] [data-slot="prompt-text"]')

/** Waits until `player` holds priority with nothing to respond to: a Priority decision whose sentence answers no spell. */
async function holdsPriority(player: Player): Promise<void> {
  await expect(player.page.locator('[data-decision="Priority"]')).toBeVisible()
  await expect(sentence(player)).not.toContainText('Responding to')
}

/** The accessible names of the stack's chips, top first. */
const stack = (player: Player) =>
  player.page
    .locator('[data-stack-chip]')
    .evaluateAll((chips) => chips.map((chip) => chip.getAttribute('aria-label')))

/** The turn banner: whose turn, which turn and which step. */
const banner = (player: Player) => player.page.locator('[data-slot="banner"]')

/** Presses the primary button of the prompt, or "End turn" in the last window of one's own turn, where it stands alone. */
const pass = (player: Player) =>
  player.page
    .locator('[data-region="controls"] :is([data-slot="primary-action"], [data-slot="secondary-action"])')
    .last()
    .click()

const handCard = (player: Player, name: string) =>
  player.page
    .locator(`ul[aria-label="${player.name}'s hand"] button[data-object-id][aria-label^="${name}"]`)
    .first()

const ownCard = (player: Player, name: string) =>
  player.page
    .locator(
      `section[aria-label="${player.name}'s battlefield"] button[data-object-id][aria-label^="${name}"]`,
    )
    .first()

/** Searches the library for the card by hand and takes it into the hand. */
async function tutor(player: Player, name: string): Promise<void> {
  const row = await openRow(player.page, 'Search for a card')
  await row.locator('[data-slot="command-apply"]').click()
  const grid = player.page.locator('[data-slot="tutor-grid"]')
  await grid
    .getByRole('button', { name: new RegExp(`^${name}`) })
    .first()
    .click()
  await player.page.locator('[data-slot="command-apply"]').click()
  await expect(grid).toHaveCount(0)
  await expect(handCard(player, name)).toBeVisible()
}

/** Adds mana of one kind to the pool by hand. */
async function addMana(player: Player, kind: string, count: number): Promise<void> {
  const row = await openRow(player.page, 'Mana')
  await row.getByRole('combobox', { name: 'Mana' }).selectOption(kind)
  await row.getByRole('button', { name: String(count), exact: true }).click()
  await apply(row, /^Add/)
}

/** Casts a hand card, choosing `target` in the prompt when it has one, and pays from the pool. */
async function cast(player: Player, name: string, target?: string): Promise<void> {
  await handCard(player, name).click()
  if (target !== undefined) {
    // A player in the prompt, or a card pressed on the table where it wears the legal mark.
    await player.page
      .locator('[data-decision] button, [data-area] button[data-highlight="legal"]', { hasText: target })
      .first()
      .click()
  }
  // A payment with one way is made at once; any other is laid out and Confirm sends it.
  const confirm = player.page.locator('[data-slot="pay-confirm"]')
  const cast = sentence(player).filter({ hasText: `Responding to your ${name}` })
  await expect(confirm.or(cast).first()).toBeVisible()
  if (await confirm.isVisible()) await confirm.click()
  await expect(cast).toBeVisible()
}

test('a counterspell, a combat trick and a sacrifice by hand, both seats reading each step', async ({
  browser,
}) => {
  test.setTimeout(6 * 60_000)
  const players = await createAndJoin(browser, [
    { name: 'Ada', deck: 'white-blue' },
    { name: 'Bo', deck: 'white-blue' },
  ])
  try {
    await everyoneReady(players)
    await Promise.all(
      players.map(({ page }) => page.getByRole('button', { name: 'Keep', exact: true }).click()),
    )
    // Whoever the seed gives the first turn walks the first part. Both seats hold Full Control, so each is asked at every window.
    const start = banner(players[0] as Player).filter({ hasText: /turn · Round 1/ })
    await expect(start).toBeVisible()
    const hostStarts = (await start.textContent())?.includes('Your turn') === true
    const [first, second] = (hostStarts ? players : players.toReversed()) as [Player, Player]
    await holdsPriority(first)
    await expect(banner(first)).toContainText('Your turn · Round 1 · Precombat main')
    for (const { page } of players) await releaseFocus(page)
    for (const { page } of players) await page.keyboard.press('Control+Shift')
    await expect(second.page.getByRole('button', { name: /Full Control held/ })).toBeVisible()

    // 1. A counterspell. The first casts a creature; the second answers with Counterspell on top of it.
    await tutor(first, 'Silvercoat Lion')
    await addMana(first, 'White', 2)
    await cast(first, 'Silvercoat Lion')
    const lion = `Silvercoat Lion, 2/2, cost 1 generic, white, Creature, cast by ${first.name}`
    await expect.poll(() => stack(first)).toEqual([`Top of the stack: ${lion}`])
    await pass(first)
    await expect(sentence(second)).toContainText(`Responding to ${first.name}'s Silvercoat Lion`)
    await expect(banner(second)).toContainText(`${first.name}'s turn · Round 1 · Precombat main`)
    await tutor(second, 'Counterspell')
    await addMana(second, 'Blue', 2)
    await cast(second, 'Counterspell', 'Silvercoat Lion')
    const counter = `Top of the stack: Counterspell, cost blue, blue, Instant, cast by ${second.name}, targeting Silvercoat Lion`
    for (const player of players) await expect.poll(() => stack(player)).toEqual([counter, lion])
    await pass(second)
    await expect(sentence(first)).toContainText(`Responding to ${second.name}'s Counterspell`)
    await pass(first)
    await holdsPriority(first)
    for (const player of players) await expect.poll(() => stack(player)).toEqual([])
    // Each seat reads its own actions in second person.
    const firstLog = await logOf(first.page, [
      /You cast Silvercoat Lion/,
      new RegExp(`${second.name} casts Counterspell targeting Silvercoat Lion`),
      /Counterspell counters Silvercoat Lion/,
      new RegExp(`${second.name} puts a card from their library into their hand`),
    ])
    const secondLog = await logOf(second.page, [
      new RegExp(`${first.name} casts Silvercoat Lion`),
      /You cast Counterspell targeting Silvercoat Lion/,
      /Counterspell counters Silvercoat Lion/,
      /You put Counterspell from your library into your hand and shuffle /,
    ])
    // A tutored card is named to its owner only.
    expect(firstLog).not.toMatch(new RegExp(`${second.name} puts Counterspell`))
    expect(secondLog).not.toMatch(new RegExp(`${first.name} puts Silvercoat Lion`))
    expect(secondLog).not.toMatch(new RegExp(`${second.name} casts|${second.name} puts`))

    // 2. A combat trick. The first attacks with a creature the second blocks, and removes the blocker at instant speed.
    await tutor(first, 'Pearled Unicorn')
    await addMana(first, 'White', 3)
    await cast(first, 'Pearled Unicorn')
    await pass(first)
    await expect(sentence(second)).toContainText(`Responding to ${first.name}'s Pearled Unicorn`)
    await pass(second)
    await holdsPriority(first)
    await ownCard(first, 'Pearled Unicorn').click({ button: 'right' })
    await first.page.locator('[data-item="unsick"]').click()
    const tokens = await openRow(second.page, 'Tokens')
    await tokens.getByRole('combobox', { name: 'Token' }).selectOption('Soldier')
    await tokens.getByRole('button', { name: '1', exact: true }).click()
    await apply(tokens, /^Create 1 Soldier/)
    await pass(first)
    await holdsPriority(second)
    await pass(second)
    await expect(banner(first)).toContainText('Beginning of combat')
    await pass(first)
    await holdsPriority(second)
    await pass(second)
    await expect(sentence(first)).toContainText(`Choose the creatures that attack ${second.name}`)
    await first.page.getByRole('button', { name: 'Choose all attackers', exact: true }).click()
    await first.page.getByRole('button', { name: 'Confirm attack', exact: true }).click()
    await expect(banner(first)).toContainText('Declare attackers')
    await pass(first)
    await holdsPriority(second)
    await pass(second)
    await expect(sentence(second)).toContainText('Choose a blocker, then the attacker it blocks')
    await ownCard(second, 'Soldier').click()
    await second.page.getByRole('button', { name: 'Confirm blocks' }).click()
    await expect(banner(first)).toContainText('Declare blockers')
    await holdsPriority(first)
    await tutor(first, 'Swords to Plowshares')
    await addMana(first, 'White', 1)
    await cast(first, 'Swords to Plowshares', 'Soldier')
    const swords = `Top of the stack: Swords to Plowshares, cost white, Instant, cast by ${first.name}, targeting Soldier`
    for (const player of players) await expect.poll(() => stack(player)).toEqual([swords])
    await pass(first)
    await expect(sentence(second)).toContainText(`Responding to ${first.name}'s Swords to Plowshares`)
    await pass(second)
    await holdsPriority(first)
    for (const player of players) await expect.poll(() => stack(player)).toEqual([])
    await expect(ownCard(second, 'Soldier')).toHaveCount(0)
    await logOf(first.page, [
      new RegExp(`You attack ${second.name} with Pearled Unicorn`),
      new RegExp(`${second.name} blocks Pearled Unicorn with Soldier`),
      /You cast Swords to Plowshares targeting Soldier/,
      /Soldier is exiled by Swords to Plowshares/,
    ])
    await logOf(second.page, [
      new RegExp(`${first.name} attacks you with Pearled Unicorn`),
      /You block Pearled Unicorn with Soldier/,
      new RegExp(`${first.name} casts Swords to Plowshares targeting Soldier`),
      /Soldier is exiled by Swords to Plowshares/,
    ])

    // 3. A sacrifice by hand, from the card's menu; both logs say it and the card leaves the battlefield.
    await ownCard(first, 'Pearled Unicorn').click({ button: 'right' })
    await first.page.locator('[data-item="sacrifice"]').click()
    await expect(ownCard(first, 'Pearled Unicorn')).toHaveCount(0)
    await expect(
      second.page.locator(
        `section[aria-label="${first.name}'s battlefield"] button[data-object-id][aria-label^="Pearled Unicorn"]`,
      ),
    ).toHaveCount(0)
    await logOf(first.page, [/You sacrifice Pearled Unicorn \(by hand\)/])
    await logOf(second.page, [new RegExp(`${first.name} sacrifices Pearled Unicorn \\(by hand\\)`)])

    for (const player of players) expect(player.errors, `${player.name}'s page errors`).toEqual([])
  } finally {
    await Promise.all(players.map(({ context }) => context.close()))
  }
})
