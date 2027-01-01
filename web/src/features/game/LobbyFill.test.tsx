// Goal: the host may give every open seat to a bot, and nobody else sees the button nor does a seat somebody holds have it; one press sends one request with the host's token and a random precon, the focus goes to the seat list, a refusal is said in the lobby's words and leaves the button, and a game that started meanwhile ends the lobby's controls.
import { screen, waitFor, within } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { tokenOf } from '@/test-utils/fakeServer'
import { GAME_ID } from '@/test-utils/gameHarness'
import { changesOf, FAILURES, openLobby, seatItems } from '@/test-utils/lobbyControls'
import { lobbyMessage } from '@/test-utils/lobbyFrames'
import { RANDOM_PRECON } from './randomDeck'

afterEach(() => window.sessionStorage.clear())

const FOUR = ['Ana', 'Bo', '', '']
const fillIn = (row: HTMLElement): HTMLElement | null =>
  within(row).queryByRole('button', { name: /^Add a bot/ })
const problem = (): Element | null => document.querySelector('[data-slot="lobby-fill-problem"]')

describe('who may add a bot, and where', () => {
  it('is the host, on each open seat', async () => {
    await openLobby({ names: FOUR })
    expect(seatItems().map((row) => fillIn(row)?.getAttribute('aria-label') ?? null)).toEqual([
      null,
      null,
      'Add a bot to seat 3',
      'Add a bot to seat 4',
    ])
  })

  it('is nobody else', async () => {
    await openLobby({ names: FOUR, seat: 1 })
    expect(screen.queryByRole('button', { name: /^Add a bot/ })).toBeNull()
  })

  it('follows the roster: the bot may be removed and its seat filled again', async () => {
    const h = await openLobby({ names: FOUR })
    const taken = (bot: string) =>
      lobbyMessage([
        ['Ana', true, false],
        ['Bo', true, false],
        [bot, bot !== '', bot !== ''],
        ['', false, false],
      ])
    h.deliver(taken('Bot'))
    expect(seatItems().map((row) => fillIn(row) !== null)).toEqual([false, false, false, true])
    expect(screen.getByRole('button', { name: 'Remove Bot from the game' })).toBeVisible()
    h.deliver(taken(''))
    expect(seatItems().map((row) => fillIn(row) !== null)).toEqual([false, false, true, true])
  })
})

describe('a press', () => {
  it('sends one request with the host’s token and a random precon, and moves the focus to the seats', async () => {
    const h = await openLobby({ names: FOUR, change: () => new Response(null, { status: 204 }) })
    await h.user.click(screen.getByRole('button', { name: 'Add a bot to seat 3' }))
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Seats' })).toHaveFocus())
    expect(changesOf(h.server)).toEqual([
      {
        method: 'PUT',
        path: `/api/games/${GAME_ID}/seats/2/bot`,
        authorization: `Bearer ${tokenOf(0)}`,
        body: { deck: RANDOM_PRECON },
      },
    ])
    expect(problem()).toBeNull()
  })

  it.each([
    ['gone', /no longer open/],
    ['server', /server/i],
    ['offline', /Could not reach the server/],
  ] as const)('says why it was refused (%s) and may be tried again', async (failure, words) => {
    const h = await openLobby({ names: FOUR, change: FAILURES[failure] })
    await h.user.click(screen.getByRole('button', { name: 'Add a bot to seat 3' }))
    await waitFor(() => expect(problem()).toHaveTextContent(words))
    expect(screen.getByRole('button', { name: 'Add a bot to seat 3' })).toBeEnabled()
  })

  it('ends the controls when the game started meanwhile', async () => {
    const h = await openLobby({ names: FOUR, change: FAILURES.started })
    await h.user.click(screen.getByRole('button', { name: 'Add a bot to seat 3' }))
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Add a bot/ })).toBeNull())
    expect(document.querySelector('[data-slot="lobby-stopped"]')).toHaveTextContent(/already started/)
  })
})
