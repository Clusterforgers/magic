// Goal: after a game with others one press leads to the same table ready to play and another to it with the deck still to choose, from the end screen and from the front page, for a seat with a token and one of the session; a page only asks while it is in view, says who waits without moving a button, brings nobody there by itself, says in words why the table did not open, and forgets the last table after an evening's break.
import { act, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { ContinueGames } from '@/features/browser/ContinueGames'
import { arrived, readiesOnArrival, startsOnArrival } from '@/lib/startOnArrival'
import { LobbyError } from '@/net/lobbyErrors'
import type { NextGame } from '@/protocol/generated'
import { renderInRouter } from '@/test-utils/router'
import { AgainLink } from './AgainLink'
import { LAST_TABLE_MS, loadLastTable, saveLastTable } from './lastTable'
import { TableAgain } from './TableAgain'
import type { AgainApi, Finished } from './useNextTable'
import { AGAIN_POLL_MS } from './useNextTable'
import { againText, peopleBeside } from './words'

const NEXT: NextGame = { game: 'g2', seat: 1, here: ['Ada'], started: false }

const fakeApi = (next: NextGame | null = null) => ({
  nextGame: vi.fn<AgainApi['nextGame']>(async () => next),
  playAgain: vi.fn<AgainApi['playAgain']>(async () => NEXT),
})

const auth = () => createAuthStore({ api: offlineAccounts, initial: { status: 'signed-out', user: null } })

afterEach(() => {
  window.sessionStorage.clear()
  vi.useRealTimers()
  arrived('g2')
})

async function atTheEnd(api: AgainApi, finished: Finished = { game: 'g1', token: 'tok' }) {
  const view = await renderInRouter(
    <AuthContext.Provider value={auth()}>
      <TableAgain api={api} finished={finished} others={['Ada', 'Cy']} />
    </AuthContext.Provider>,
  )
  return { ...view, user: userEvent.setup() }
}

describe('the end screen', () => {
  it.each([
    ['Play again', true],
    ['Another deck', false],
  ])('%s leads to the table with the old credential', async (button, ready) => {
    for (const token of ['tok', undefined]) {
      const api = fakeApi()
      const { user, router, unmount } = await atTheEnd(api, { game: 'g1', token })
      await user.dblClick(screen.getByRole('button', { name: button }))
      await waitFor(() => expect(router.state.location.pathname).toBe('/game/g2'))
      expect(router.state.location.hash).toBe(token === undefined ? '' : 'seat=1&token=tok')
      expect(api.playAgain.mock.calls).toEqual([['g1', { token }]])
      expect(readiesOnArrival('g2')).toBe(ready)
      // The lobby is shown: it says who is still missing.
      expect(startsOnArrival('g2')).toBe(false)
      arrived('g2')
      unmount()
    }
  })

  it('says who waits once somebody is there, moves nobody and keeps its buttons', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const api = fakeApi()
    const { router } = await atTheEnd(api)
    const line = () => document.querySelector('[data-slot="again-words"]')
    const buttons = () => screen.getAllByRole('button').map((button) => button.textContent)
    await waitFor(() => expect(api.nextGame).toHaveBeenCalled())
    expect(line()).toHaveTextContent('With Ada and Cy, same decks.')
    const before = buttons()
    api.nextGame.mockResolvedValue(NEXT)
    await act(() => vi.advanceTimersByTimeAsync(AGAIN_POLL_MS))
    expect(line()).toHaveTextContent('Ada is waiting for you.')
    expect(buttons()).toEqual(before)
    expect(router.state.location.pathname).not.toBe('/game/g2')
    expect(api.playAgain).not.toHaveBeenCalled()
  })

  it('asks nothing while the page is out of view', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const hidden = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
    const api = fakeApi()
    await atTheEnd(api)
    await act(() => vi.advanceTimersByTimeAsync(3 * AGAIN_POLL_MS))
    expect(api.nextGame).not.toHaveBeenCalled()
    hidden.mockReturnValue('visible')
    act(() => void document.dispatchEvent(new Event('visibilitychange')))
    expect(api.nextGame).toHaveBeenCalledTimes(1)
    hidden.mockRestore()
  })

  it.each([
    ['seat_gone', 409, /gave up your seat/],
    ['rate_limited', 429, /Too many tables/],
    ['not_found', 404, /cannot be opened again/],
  ] as const)('says why it stays: %s', async (code, status, words) => {
    const api = fakeApi()
    api.playAgain.mockRejectedValue(new LobbyError(code, status, 'no'))
    const { user, router } = await atTheEnd(api)
    await user.click(screen.getByRole('button', { name: 'Play again' }))
    expect(await screen.findByText(words)).toBeInTheDocument()
    expect(router.state.location.pathname).not.toBe('/game/g2')
  })
})

describe('beside other controls on a phone', () => {
  const offer = { next: null, going: null, problem: null, others: ['Bartholomew'], go: () => undefined }
  it.each([
    [undefined, null, 'Play again with Bartholomew'],
    ['words', null, 'Play again'],
    ['sign', null, ''],
    ['words', 'The table is gone.', 'The table is gone.'],
    ['sign', 'The table is gone.', 'The table is gone.'],
  ] as const)('short as %s with the trouble %s it shows "%s" and says all of it', (short, problem, shown) => {
    render(<AgainLink offer={{ ...offer, problem }} short={short} />)
    const button = screen.getByRole('button', { name: problem ?? 'Play again with Bartholomew' })
    expect(button).toHaveTextContent(new RegExp(`^${shown}$`))
    expect(button).toHaveAttribute('title', problem ?? 'Play again with Bartholomew')
  })
})

describe('the front page', () => {
  const show = async (again: AgainApi) => {
    const api = { ...again, getGame: () => Promise.reject(new Error('no game')) }
    return renderInRouter(
      <AuthContext.Provider value={auth()}>
        <ContinueGames api={api} />
      </AuthContext.Provider>,
    )
  }

  it('offers a guest the table of the game just finished', async () => {
    saveLastTable({ game: 'g1', token: 'tok', others: ['Ada'], at: Date.now() })
    const api = fakeApi()
    const { router } = await show(api)
    const user = userEvent.setup()
    await user.click(screen.getByRole('button', { name: 'Play again with Ada' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/game/g2'))
    expect(router.state.location.hash).toBe('seat=1&token=tok')
    expect(loadLastTable()).toBeNull()
  })

  it('says who waits there', async () => {
    saveLastTable({ game: 'g1', others: ['Ada', 'Cy'], at: Date.now() })
    await show(fakeApi(NEXT))
    expect(await screen.findByRole('button', { name: 'Play again: Ada waiting' })).toBeInTheDocument()
  })

  it('asks and shows nothing without a last table', async () => {
    const api = fakeApi()
    await show(api)
    expect(screen.queryByRole('button')).toBeNull()
    expect(api.nextGame).not.toHaveBeenCalled()
  })
})

describe('the last table', () => {
  it.each([
    ['fresh', 0, true],
    ['after a short break', LAST_TABLE_MS, true],
    ['the next day', LAST_TABLE_MS + 1, false],
  ])('%s', (_, age, kept) => {
    saveLastTable({ game: 'g1', others: ['Ada'], at: 1000 })
    expect(loadLastTable(1000 + age) !== null).toBe(kept)
  })

  it.each(['', '{', '[]', '{"game":"g1"}', '{"game":"g1","others":[1],"at":1}'])('ignores %j', (text) => {
    window.sessionStorage.setItem('magic.lastTable', text)
    expect(loadLastTable(1)).toBeNull()
  })
})

describe('the words', () => {
  it.each([
    [null, ['Ada'], 'With Ada, same decks.'],
    [null, [], 'Same decks, same rules.'],
    [{ ...NEXT, here: [] }, ['Ada', 'Bo', 'Cy'], 'With Ada, Bo and Cy, same decks.'],
    [{ ...NEXT, here: ['Ada', 'Bo'] }, ['Ada', 'Bo', 'Cy'], 'Ada and Bo are waiting for you.'],
    [{ ...NEXT, started: true }, ['Ada'], 'The next game has begun.'],
  ] as const)('of %j', (next, others, text) => {
    expect(againText(next === null ? null : { ...next, here: [...next.here] }, others)).toBe(text)
  })

  it('leaves the bots out', () => {
    const seats = ['Ada', 'Bot', 'Bo', 'Bot 2', 'Botanist'].map((name, seat) => ({ seat, name }))
    expect(peopleBeside(seats, 0)).toEqual(['Bo', 'Botanist'])
  })
})
