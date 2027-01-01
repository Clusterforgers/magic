/** Goal: a guest's Play page leads back to the seats this browser kept, the one opened last first and named after the others, while the game is in its lobby or runs; one that is over is not offered, one the server does not know is forgotten, and a question that fails keeps the seat and says nothing. */
import { renderHook, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { keepSeat, keptSeats } from '@/lib/keptSeats'
import { ApiError } from '@/net/api'
import type { Api } from '@/net/api'
import type { GameInfo } from '@/protocol/generated'
import { useKeptGames } from './useKeptGames'

afterEach(() => localStorage.clear())

const info = (over: Partial<GameInfo>): GameInfo =>
  ({
    started: true,
    seats: [
      { seat: 0, name: 'Ada' },
      { seat: 1, name: 'Cy' },
      { seat: 2, name: '' },
    ],
    connected: [],
    result: null,
    ...over,
  }) as GameInfo

function open(answer: Api['getGame']) {
  const api = { getGame: vi.fn(answer) }
  return { api, hook: renderHook(() => useKeptGames(api)).result }
}

describe('the games a guest may go back to', () => {
  it.each([
    [info({}), ['Continue your game with Ada']],
    [info({ started: false }), ['Back to your lobby with Ada']],
    [info({ started: false, seats: [{ seat: 1, name: 'Cy' }] }), ['Back to your lobby']],
    [info({ result: 'Draw' }), []],
  ])('case %#', async (answer, texts) => {
    keepSeat({ game: 'g1', seat: 1, token: 't' })
    const { api, hook } = open(async () => answer)
    await waitFor(() => expect(api.getGame).toHaveBeenCalledWith('g1'))
    await waitFor(() => expect(hook.current.map((game) => game.text)).toEqual(texts))
  })

  it.each([
    [new ApiError('not_found', 404, 'x'), 0],
    [new ApiError('network', 0, 'x'), 1],
  ])('after %s keeps %d seats and offers none', async (error, left) => {
    keepSeat({ game: 'g1', seat: 1, token: 't' })
    const { hook } = open(() => Promise.reject(error))
    await waitFor(() => expect(keptSeats()).toHaveLength(left))
    expect(hook.current).toEqual([])
  })

  it('asks nothing when no seat is kept', () => {
    expect(open(async () => info({})).api.getGame).not.toHaveBeenCalled()
  })
})
