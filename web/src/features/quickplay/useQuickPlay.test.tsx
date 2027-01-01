// Goal: Play on a deck makes a game at once against the opponents of the last quick game, once however often it is pressed; it asks in the dialog instead the first time and for a guest without a name, and shows there why a game could not be made; the narrow button beside it always asks, and is there only where Play does not. The deck of the last game is offered again to whom it is still open.
import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { saveGuestName } from '@/features/browser/guestName'
import { arrived } from '@/lib/startOnArrival'
import { ApiError } from '@/net/api'
import { renderInRouter } from '@/test-utils/router'
import type { QuickPlayApis } from './makeQuickGame'
import { PlayDeck } from './PlayDeck'
import { againstText, hasChoice, loadLastDeck, saveChoice, saveLastDeck } from './quickPlay'
import type { QuickChoice } from './quickPlay'
import { useQuickPlay } from './useQuickPlay'

const BURN = { id: 'd1', name: 'Burn', format: 'freeform' }
const BOTS: QuickChoice = { against: 'bots', players: 3, level: 'hard', freeHands: false }

afterEach(() => {
  window.localStorage.clear()
  window.sessionStorage.clear()
  arrived('g1')
})

function Page({ apis }: { apis: Partial<QuickPlayApis> }) {
  const { start, play, atOnce, last, starting, dialog } = useQuickPlay(apis)
  return (
    <>
      <PlayDeck
        name={BURN.name}
        atOnce={atOnce}
        starting={starting === BURN.id}
        onStart={(from) => start(BURN, from)}
        onChoose={(from) => play(BURN, from)}
      />
      <output data-testid="last">{last?.name ?? 'none'}</output>
      {dialog}
    </>
  )
}

interface Options {
  choice?: QuickChoice
  account?: string
  guest?: string
  error?: Error
}

async function show({ choice, account, guest, error }: Options) {
  if (choice !== undefined) saveChoice(choice)
  if (guest !== undefined) saveGuestName(guest)
  const createGame = vi.fn<QuickPlayApis['games']['createGame']>(() =>
    error === undefined
      ? Promise.resolve({ game: 'g1', code: 'K7M29QXA', seats: [{ seat: 0, token: 'tok' }] })
      : Promise.reject(error),
  )
  const apis = {
    games: { createGame, listDecks: async () => [{ id: 'green', name: 'Green' }] },
    precons: { list: async () => ({ precons: [], judging: false }) },
  } as unknown as Partial<QuickPlayApis>
  const auth = createAuthStore({
    api: { ...offlineAccounts, myGames: async () => [] },
    initial:
      account === undefined
        ? { status: 'signed-out', user: null }
        : { status: 'signed-in', user: { id: 'u1', username: account, is_admin: false } },
  })
  const view = await renderInRouter(
    <AuthContext.Provider value={auth}>
      <Page apis={apis} />
    </AuthContext.Provider>,
  )
  return {
    ...view,
    createGame,
    user: userEvent.setup(),
    main: screen.getByRole('button', { name: 'Play Burn' }),
  }
}

const opponents = () => screen.queryByRole('button', { name: 'Choose opponents for Burn' })

describe('one press', () => {
  it.each<[string, Options, string, number]>([
    ['an account, against the remembered bots', { choice: BOTS, account: 'ada' }, 'ada', 3],
    ['a guest whose name is known', { choice: { ...BOTS, players: 2 }, guest: 'Bea' }, 'Bea', 2],
    ['friends, whose lobby it opens', { choice: { ...BOTS, against: 'friends' }, account: 'ada' }, 'ada', 3],
  ])('plays for %s', async (_, options, name, seats) => {
    const { user, main, createGame, router } = await show(options)
    await user.dblClick(main)
    await waitFor(() => expect(router.state.location.pathname).toBe('/game/g1'))
    expect(createGame).toHaveBeenCalledTimes(1)
    const sent = createGame.mock.calls[0]?.[0]
    expect(sent?.seats).toHaveLength(seats)
    expect(sent?.seats[0]).toEqual({ name, deck: 'd1' })
    expect(loadLastDeck()).toEqual(BURN)
  })

  it('shows in the dialog why no game was made, with the deck still chosen', async () => {
    const error = new ApiError('unknown_deck', 404, 'no such deck')
    const { user, main } = await show({ choice: BOTS, account: 'ada', error })
    await user.click(main)
    expect(await screen.findByRole('dialog', { name: 'Play Burn' })).toHaveTextContent(
      'Burn is no longer on the server.',
    )
  })
})

describe('asking first', () => {
  it.each<[string, Options]>([
    ['the first time', { account: 'ada' }],
    ['a guest without a name', { choice: BOTS }],
  ])('opens the dialog %s, with no second button beside Play', async (_, options) => {
    const { user, main, createGame } = await show(options)
    expect(opponents()).toBeNull()
    expect(main).toHaveAttribute('aria-haspopup', 'dialog')
    await user.click(main)
    expect(await screen.findByRole('dialog', { name: 'Play Burn' })).toBeInTheDocument()
    expect(createGame).not.toHaveBeenCalled()
  })

  it('opens the dialog from the button beside Play', async () => {
    const { user, createGame } = await show({ choice: BOTS, account: 'ada' })
    await user.click(opponents() as HTMLElement)
    expect(await screen.findByRole('radio', { name: '3' })).toBeChecked()
    expect(createGame).not.toHaveBeenCalled()
  })
})

const PRECON = { id: 'precon:c21', name: 'Quantum Quandrix', format: 'commander' }

describe('the last deck, written out', () => {
  it.each<[string, Options, typeof BURN | null, string | null]>([
    ['an account, its own deck', { choice: BOTS, account: 'ada' }, BURN, 'Burn'],
    ['an account, a precon', { choice: BOTS, account: 'ada' }, PRECON, 'Quantum Quandrix'],
    ['a named guest, a precon', { choice: BOTS, guest: 'Bea' }, PRECON, 'Quantum Quandrix'],
    ['a guest, the deck of an account signed out', { choice: BOTS, guest: 'Bea' }, BURN, null],
    ['a guest without a name', { choice: BOTS }, PRECON, null],
    ['the first time', { account: 'ada' }, BURN, null],
    ['no last deck', { choice: BOTS, account: 'ada' }, null, null],
  ])('%s', async (_, options, deck, offered) => {
    if (deck !== null) saveLastDeck(deck)
    await show(options)
    expect(screen.getByTestId('last')).toHaveTextContent(offered ?? 'none')
  })

  it('says the deck and the opponents on its two buttons', async () => {
    saveChoice(BOTS)
    const press = vi.fn()
    await renderInRouter(
      <PlayDeck wide atOnce name="Burn" starting={false} onStart={press} onChoose={press} />,
    )
    expect(screen.getByRole('button', { name: 'Play Burn' })).toHaveTextContent('Play Burn')
    expect(
      screen.getByRole('button', { name: '2 bots: choose another deck or opponents' }),
    ).toHaveTextContent('2 bots')
  })
})

describe('the choice in words', () => {
  it.each<[Partial<QuickChoice>, string]>([
    [{ players: 2 }, '1 bot'],
    [{ players: 4 }, '3 bots'],
    [{ against: 'friends' }, 'Friends'],
  ])('%j reads %s', (part, words) => {
    expect(againstText({ ...BOTS, ...part })).toBe(words)
  })

  it('is the player’s own only once a game was made', () => {
    expect(hasChoice()).toBe(false)
    saveChoice(BOTS)
    expect(hasChoice()).toBe(true)
  })
})
