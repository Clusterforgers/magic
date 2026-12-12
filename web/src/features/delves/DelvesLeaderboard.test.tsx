// Goal: the leaderboard opens on the greatest Heat whatever order the boards come in, offers one tab per Heat from Heroic to Casual that a keyboard reaches, lists each entry with its rank, depth in words (floors cleared, then bosses beaten below them), commanders, party size, day and a chip of its deck's origin (a precon names itself on hover; an older run has none), says when a Heat has no run yet, and says when it could not load.
import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { DelveError } from '@/net/delves'
import { renderInRouter } from '@/test-utils/router'
import { DelvesLeaderboard } from './DelvesLeaderboard'
import { depthWords, originChip } from './model'
import { delveView, fakeDelves, LEADERBOARD } from './fakeDelves'

describe('depthWords', () => {
  it.each([
    [0, 1, '1 boss'],
    [0, 3, '3 bosses'],
    [1, 0, '1 floor'],
    [2, 1, '2 floors + 1 boss'],
    [3, 2, '3 floors + 2 bosses'],
  ])('%i floors and %i bosses read "%s"', (floors, bosses, words) => {
    expect(depthWords({ floors, bosses })).toBe(words)
  })
})

describe('originChip', () => {
  it.each([
    [undefined, null],
    ['Own', { label: 'Own deck', title: 'A deck the player built' }],
    ['BuiltIn', { label: 'Starter', title: 'A built-in starter deck' }],
    [
      { Precon: { name: 'Corrupting Influence' } },
      { label: 'Precon', title: 'Precon: Corrupting Influence' },
    ],
  ] as const)('%j reads %j', (origin, chip) => {
    expect(originChip(origin)).toEqual(chip)
  })
})

describe('DelvesLeaderboard', () => {
  it('tags each run with its deck origin, a precon by name, and an older run with none', async () => {
    await renderInRouter(<DelvesLeaderboard client={fakeDelves(delveView())} />)
    const list = await screen.findByRole('list', { name: 'Heroic leaderboard' })
    const rows = within(list).getAllByRole('listitem')
    const precon = within(rows[0]!).getByText('Precon')
    expect(precon).toHaveAttribute('title', 'Precon: Corrupting Influence')
    expect(within(rows[1]!).getByText('Own deck')).toBeVisible()
    await userEvent.setup().click(screen.getByRole('tab', { name: 'Casual' }))
    const casual = within(screen.getByRole('list', { name: 'Casual leaderboard' })).getAllByRole('listitem')
    expect(within(casual[0]!).queryByText(/Precon|Own deck|Starter/)).toBeNull()
  })

  it.each([
    ['as sent', LEADERBOARD.boards],
    ['lowest first', [...LEADERBOARD.boards].reverse()],
  ])('opens on Heroic with the tabs from the greatest Heat (%s)', async (_, boards) => {
    const client = { ...fakeDelves(delveView()), leaderboard: async () => ({ boards }) }
    await renderInRouter(<DelvesLeaderboard client={client} />)
    const tabs = await screen.findAllByRole('tab')
    expect(tabs.map((tab) => tab.textContent)).toEqual(['Heroic', 'Seasoned', 'Casual'])
    expect(screen.getByRole('tab', { name: 'Heroic' })).toHaveAttribute('aria-selected', 'true')
    const list = screen.getByRole('list', { name: 'Heroic leaderboard' })
    const rows = within(list).getAllByRole('listitem')
    expect(rows).toHaveLength(2)
    expect(rows[0]).toHaveTextContent('1Ana')
    expect(rows[0]).toHaveTextContent('2 floors + 1 boss')
    expect(rows[0]).toHaveTextContent('Party of 3')
    expect(rows[0]).toHaveTextContent('2026-11-12')
    expect(rows[1]).toHaveTextContent('Thrasios, Triton Hero & Tymna the Weaver')
    expect(rows[1]).toHaveTextContent('Solo')
  })

  it('switches Heat from the keyboard and says when a Heat has no run', async () => {
    const user = userEvent.setup()
    await renderInRouter(<DelvesLeaderboard client={fakeDelves(delveView())} />)
    await user.click(await screen.findByRole('tab', { name: 'Heroic' }))
    await user.keyboard('{ArrowRight}')
    expect(screen.getByRole('tab', { name: 'Seasoned' })).toHaveFocus()
    await user.keyboard('{Enter}')
    expect(await screen.findByText('No run at Seasoned yet.')).toBeVisible()
    await user.click(screen.getByRole('tab', { name: 'Casual' }))
    expect(within(screen.getByRole('list', { name: 'Casual leaderboard' })).getByText('Cato')).toBeVisible()
  })

  it('says when the leaderboard could not load', async () => {
    const client = {
      ...fakeDelves(delveView()),
      leaderboard: async () => {
        throw new DelveError('unavailable', 503, 'Try again later.')
      },
    }
    await renderInRouter(<DelvesLeaderboard client={client} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not load the leaderboard.')
  })
})
