// Goal: the Play dialog asks a guest for a name and nobody else, sends the deck with the chosen table, says in words why a game could not be made without closing, remembers the choices and the deck, and offers the account's own decks when none was picked.
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { arrived, startsOnArrival } from '@/lib/startOnArrival'
import { ApiError } from '@/net/api'
import type { CreateGameRequest } from '@/net/api'
import { renderInRouter } from '@/test-utils/router'
import { saveLastDeck } from './quickPlay'
import type { PlayDeck } from './quickPlay'
import { QuickPlayDialog } from './QuickPlayDialog'
import type { QuickPlayApis } from './makeQuickGame'

afterEach(() => {
  window.localStorage.clear()
  arrived('g1')
})

const BURN: PlayDeck = { id: 'd1', name: 'Burn', format: 'freeform' }
const CREATED = { game: 'g1', code: 'K7M29QXA', seats: [{ seat: 0, token: 'tok0' }] }

interface Options {
  deck?: PlayDeck | null
  user?: string
  error?: Error
}

async function open({ deck = BURN, user, error }: Options = {}) {
  const createGame = vi.fn<QuickPlayApis['games']['createGame']>(() =>
    error === undefined ? Promise.resolve(CREATED) : Promise.reject(error),
  )
  const apis = {
    games: { createGame, listDecks: async () => [{ id: 'green', name: 'Green' }] },
    precons: { list: async () => ({ precons: [], card_data: true }) },
    decks: { list: async () => [{ id: 'mine', name: 'Elves', format: 'modern' }] },
  } as unknown as QuickPlayApis
  const auth = createAuthStore({
    api: { ...offlineAccounts, myGames: async () => [] },
    initial:
      user === undefined
        ? { status: 'signed-out', user: null }
        : { status: 'signed-in', user: { id: 'u1', username: user, is_admin: false } },
  })
  const view = await renderInRouter(
    <AuthContext.Provider value={auth}>
      <QuickPlayDialog deck={deck} open onCancel={vi.fn()} onClosed={vi.fn()} apis={apis} />
    </AuthContext.Provider>,
  )
  const dialog = within(await screen.findByRole('dialog'))
  return { ...view, createGame, dialog, user: userEvent.setup() }
}

const sent = (createGame: { mock: { calls: unknown[][] } }) =>
  createGame.mock.calls[0]?.[0] as CreateGameRequest

describe('who plays', () => {
  it('asks a guest for a name first and starts nothing without one', async () => {
    const { dialog, createGame, user } = await open()
    const name = dialog.getByRole('textbox', { name: 'Your name' })
    await waitFor(() => expect(name).toHaveFocus())
    await user.click(dialog.getByRole('button', { name: 'Start game' }))
    expect(createGame).not.toHaveBeenCalled()
    expect(name).toHaveFocus()
    expect(name).toHaveAccessibleDescription(/name/i)
    await user.type(name, 'Ada{Enter}')
    await waitFor(() => expect(sent(createGame).seats[0]).toEqual({ name: 'Ada', deck: 'd1' }))
  })

  it('takes a signed-in player by their username, one press of Enter from the game', async () => {
    const { dialog, createGame, user, router } = await open({ user: 'ada' })
    expect(dialog.queryByRole('textbox')).toBeNull()
    await waitFor(() => expect(dialog.getByRole('button', { name: 'Start game' })).toHaveFocus())
    await user.keyboard('{Enter}')
    await waitFor(() => expect(router.state.location.pathname).toBe('/game/g1'))
    expect(sent(createGame).seats[0]).toEqual({ name: 'ada', deck: 'd1' })
    expect(startsOnArrival('g1')).toBe(true)
  })
})

describe('the table', () => {
  it.each([
    ['bots', 'Start game'],
    ['friends', 'Open lobby'],
  ])(
    'has free new opening hands off at first, in one press for %s, and remembers them',
    async (against, go) => {
      const first = await open({ user: 'ada' })
      const hands = first.dialog.getByRole('switch', { name: 'Free new opening hands, any number' })
      expect(hands).not.toBeChecked()
      // A switch most games leave off takes one short line, not a paragraph to read before every game.
      const row = hands.closest('[data-slot="free-hands"]')?.textContent ?? ''
      expect(row.split(/\s+/).length).toBeLessThanOrEqual(6)
      if (against === 'friends') await first.user.click(first.dialog.getByRole('radio', { name: /Friends/ }))
      await first.user.click(first.dialog.getByRole('switch', { name: 'Free new opening hands, any number' }))
      await first.user.click(first.dialog.getByRole('button', { name: go }))
      await waitFor(() => expect(sent(first.createGame).house_rules).toEqual({ free_mulligans: 100 }))
      first.unmount()
      const second = await open({ user: 'ada' })
      expect(second.dialog.getByRole('switch', { name: 'Free new opening hands, any number' })).toBeChecked()
    },
  )

  it('opens a lobby that waits for the friends, and remembers the choice', async () => {
    const first = await open({ user: 'ada' })
    await first.user.click(first.dialog.getByRole('radio', { name: /Friends/ }))
    await first.user.click(first.dialog.getByRole('radio', { name: '2' }))
    await first.user.click(first.dialog.getByRole('button', { name: 'Open lobby' }))
    await waitFor(() => expect(first.router.state.location.pathname).toBe('/game/g1'))
    expect(sent(first.createGame)).toMatchObject({ held: 1, visibility: 'public' })
    expect(sent(first.createGame).seats).toHaveLength(2)
    expect(startsOnArrival('g1')).toBe(false)
    first.unmount()
    const next = await open({ user: 'ada' })
    expect(next.dialog.getByRole('radio', { name: /Friends/ })).toBeChecked()
    expect(next.dialog.getByRole('radio', { name: '2' })).toBeChecked()
  })

  it('offers the own decks beside a random precon when no deck was picked', async () => {
    const { dialog, createGame, user } = await open({ deck: null, user: 'ada' })
    await dialog.findByRole('option', { name: 'Elves' })
    const decks = dialog.getByRole('combobox', { name: 'Your deck' })
    expect(
      within(decks)
        .getAllByRole('option')
        .map((option) => option.textContent),
    ).toEqual(['Random precon', 'Elves'])
    await user.selectOptions(decks, 'Elves')
    await user.click(dialog.getByRole('button', { name: 'Start game' }))
    await waitFor(() => expect(sent(createGame).seats[0]).toEqual({ name: 'ada', deck: 'mine' }))
    expect(sent(createGame).format).toBe('normal')
  })
})

describe('the last deck', () => {
  const shown = (dialog: Awaited<ReturnType<typeof open>>['dialog']) =>
    (dialog.getByRole('combobox', { name: 'Your deck' }) as HTMLSelectElement).selectedOptions[0]?.textContent

  it.each([
    ['an own deck that is still there', { id: 'mine', name: 'Elves', format: 'modern' }, 'Elves'],
    ['an own deck that is gone', { id: 'gone', name: 'Old', format: 'modern' }, 'Random precon'],
    ['a precon', { id: 'precon:a', name: 'Eldrazi Unbound', format: 'commander' }, 'Eldrazi Unbound'],
  ])('comes first in the next quick game: %s', async (_, last, first) => {
    saveLastDeck(last)
    const { dialog } = await open({ deck: null, user: 'ada' })
    await dialog.findByRole('option', { name: 'Elves' })
    expect(shown(dialog)).toBe(first)
  })

  it('is kept when a game starts, and a guest finds a precon again too', async () => {
    const eldrazi = { id: 'precon:a', name: 'Eldrazi Unbound', format: 'freeform' }
    const first = await open({ deck: eldrazi })
    await first.user.type(first.dialog.getByRole('textbox', { name: 'Your name' }), 'Ada{Enter}')
    await waitFor(() => expect(first.createGame).toHaveBeenCalledOnce())
    first.unmount()
    const { dialog } = await open({ deck: null })
    expect(shown(dialog)).toBe('Eldrazi Unbound')
  })
})

describe('a slow way to the game', () => {
  it('keeps the dialog busy until the game page stands, so a second press makes no second game', async () => {
    const { dialog, createGame, user, router } = await open({ user: 'ada' })
    const leave = vi.spyOn(router, 'navigate').mockReturnValue(new Promise<void>(() => {}))
    const go = dialog.getByRole('button', { name: 'Start game' })
    await user.click(go)
    await waitFor(() => expect(leave).toHaveBeenCalledOnce())
    await user.click(go)
    expect(go).toHaveAttribute('aria-disabled', 'true')
    expect(createGame).toHaveBeenCalledOnce()
  })
})

describe('a game that cannot be made', () => {
  it.each([
    ['a deck without cards', BURN, new ApiError('unknown', 422, 'x'), /Burn has no cards a game can play/],
    [
      'a deck deleted elsewhere',
      BURN,
      new ApiError('unknown_deck', 400, 'x'),
      /Burn is no longer on the server/,
    ],
    ['a lost connection', BURN, new ApiError('network', 0, 'x'), /./],
    [
      'no precons for the bots',
      { ...BURN, format: 'commander' },
      undefined,
      /no Commander precon for the bots/,
    ],
  ])('%s is named, and the dialog stays for another try', async (_, deck, error, words) => {
    const { dialog, user } = await open({ deck, error, user: 'ada' })
    const start = dialog.getByRole('button', { name: 'Start game' })
    await user.click(start)
    expect(await dialog.findByRole('alert')).toHaveTextContent(words)
    await waitFor(() => expect(start).toBeEnabled())
  })
})
