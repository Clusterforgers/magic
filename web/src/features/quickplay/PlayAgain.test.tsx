// Goal: "Play again" makes the same quick game in one press (the deck, the seats, the level, the bots' decks and free new hands), takes the player to it with its lobby starting by itself, sends once however often it is pressed, and says in words why a game could not be made; only the tab that made a game against bots has a setup to play again.
import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { arrived, startsOnArrival } from '@/lib/startOnArrival'
import { ApiError } from '@/net/api'
import { renderInRouter } from '@/test-utils/router'
import type { QuickPlayApis } from './makeQuickGame'
import { PlayAgain } from './PlayAgain'
import { loadSetup, saveSetup } from './quickPlay'
import type { QuickSetup } from './quickPlay'

const PRECON: QuickSetup = {
  choice: { against: 'bots', players: 3, level: 'hard', freeHands: true },
  deck: { id: 'precon:C17', name: 'Arcane Wizardry', format: 'commander' },
  name: 'Ada',
  botDecks: ['precon:a', 'precon:b'],
}
const BURN: QuickSetup = {
  choice: { against: 'bots', players: 2, level: 'easy', freeHands: false },
  deck: { id: 'd1', name: 'Burn', format: 'freeform' },
  name: 'Ada',
  botDecks: [],
}

afterEach(() => {
  window.sessionStorage.clear()
  arrived('g2')
})

async function show(setup: QuickSetup, createGame: QuickPlayApis['games']['createGame']) {
  const onChoose = vi.fn()
  const list = vi.fn(async () => ({ precons: [], judging: false }))
  const apis = {
    games: { createGame, listDecks: async () => [{ id: 'green', name: 'Green' }] },
    precons: { list },
  } as unknown as QuickPlayApis
  const auth = createAuthStore({ api: offlineAccounts, initial: { status: 'signed-out', user: null } })
  const view = await renderInRouter(
    <AuthContext.Provider value={auth}>
      <PlayAgain setup={setup} onChoose={onChoose} apis={apis} />
    </AuthContext.Provider>,
  )
  return {
    ...view,
    list,
    onChoose,
    user: userEvent.setup(),
    again: screen.getByRole('button', { name: 'Play again' }),
  }
}

const made = () =>
  vi.fn<QuickPlayApis['games']['createGame']>(async () => ({
    game: 'g2',
    code: 'K7M29QXA',
    seats: [{ seat: 0, token: 'tok2' }],
  }))

describe('one press', () => {
  it.each([
    ['a Commander precon', PRECON],
    ['a Normal deck', BURN],
  ])('makes the same game again with %s', async (_, setup) => {
    const createGame = made()
    const { user, again, router, list } = await show(setup, createGame)
    await user.dblClick(again)
    await waitFor(() => expect(router.state.location.pathname).toBe('/game/g2'))
    expect(router.state.location.hash).toBe('seat=0&token=tok2')
    expect(startsOnArrival('g2')).toBe(true)
    expect(createGame).toHaveBeenCalledTimes(1)
    const sent = createGame.mock.calls[0]?.[0]
    expect(sent?.seats).toHaveLength(setup.choice.players)
    expect(sent?.seats[0]).toEqual({ name: 'Ada', deck: setup.deck.id })
    for (const seat of sent?.seats.slice(1) ?? [])
      expect(seat).toMatchObject({ bot: true, level: setup.choice.level })
    if (setup.botDecks.length > 0)
      expect(sent?.seats.slice(1).map((seat) => seat.deck)).toEqual(setup.botDecks)
    expect(sent?.house_rules).toEqual(setup.choice.freeHands ? { free_mulligans: 100 } : undefined)
    // The same bots sit down again: nothing is drawn anew.
    expect(list).not.toHaveBeenCalled()
    // The new game can be played again in its turn.
    expect(loadSetup('g2')).toEqual(setup)
  })

  it.each([
    ['2 bots', PRECON],
    ['1 bot', BURN],
  ])('has the way to another game beside it, reading %s', async (words, setup) => {
    const createGame = made()
    const { user, onChoose } = await show(setup, createGame)
    await user.click(screen.getByRole('button', { name: `${words}: choose another deck or opponents` }))
    expect(onChoose).toHaveBeenCalledTimes(1)
    expect(createGame).not.toHaveBeenCalled()
  })

  it('says why when the deck is gone, and can be pressed again', async () => {
    const createGame = vi.fn<QuickPlayApis['games']['createGame']>(async () => {
      throw new ApiError('unknown_deck', 404, 'no such deck')
    })
    const { user, again } = await show(BURN, createGame)
    await user.click(again)
    expect(await screen.findByRole('alert')).toHaveTextContent('Burn is no longer on the server.')
    await user.click(again)
    expect(createGame).toHaveBeenCalledTimes(2)
  })
})

describe('the setup a tab keeps', () => {
  it('belongs to its game alone, and to games against bots', () => {
    saveSetup('g1', PRECON)
    expect(loadSetup('g1')).toEqual(PRECON)
    expect(loadSetup('g2')).toBeNull()
    saveSetup('g3', { ...PRECON, choice: { ...PRECON.choice, against: 'friends' } })
    expect(loadSetup('g3')).toBeNull()
  })

  it.each(['', '{', 'null', '{"game":"g1"}', '{"game":"g1","setup":{"choice":{"against":"bots"}}}'])(
    'is none from a damaged store: %s',
    (text) => {
      expect(loadSetup('g1', { getItem: () => text, setItem: () => undefined })).toBeNull()
    },
  )
})
