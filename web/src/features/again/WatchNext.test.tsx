// Goal: who watched a game is offered the next one of its table where they are: a line waits without a button, asks again by itself, keeps its place and its size when the game begins, leads to that game, and says the same when an answer does not come.
import { act, cleanup, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { renderInRouter } from '@/test-utils/router'
import { AGAIN_POLL_MS } from './useNextTable'
import { WatchNext } from './WatchNext'

beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }))
afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

describe('the next game of a table somebody watched', () => {
  it('waits in words and leads there once it runs', async () => {
    const nextToWatch = vi
      .fn<(game: string) => Promise<string | null>>()
      .mockResolvedValueOnce(null)
      .mockRejectedValueOnce(new Error('down'))
      .mockResolvedValue('g2')
    const onFound = vi.fn()
    await renderInRouter(
      <WatchNext api={{ nextToWatch }} game="g1" players={['Ana', 'Bo']} onFound={onFound} />,
    )
    const line = 'If Ana and Bo play again, you can watch from here.'
    const room = screen.getByText(line).parentElement?.className
    expect(screen.queryByRole('link')).toBeNull()
    await act(() => vi.advanceTimersByTimeAsync(AGAIN_POLL_MS))
    expect(screen.getByText(line)).toBeVisible()
    expect(onFound).not.toHaveBeenCalled()
    await act(() => vi.advanceTimersByTimeAsync(AGAIN_POLL_MS))
    expect(screen.getByRole('link', { name: 'Watch' })).toHaveAttribute('href', '/watch/g2')
    expect(screen.getByText('Ana and Bo are playing again.').parentElement?.className).toBe(room)
    expect(onFound).toHaveBeenCalled()
    expect(nextToWatch).toHaveBeenCalledWith('g1')
  })

  it.each([
    [[], 'If the players play again, you can watch from here.'],
    [['Ana'], 'If Ana plays again, you can watch from here.'],
  ])('names who sat there: %j', async (players, words) => {
    const nextToWatch = () => Promise.resolve(null)
    await renderInRouter(
      <WatchNext api={{ nextToWatch }} game="g1" players={players} onFound={() => undefined} />,
    )
    expect(screen.getByText(words)).toBeVisible()
  })

  it.each([
    [[], 'The players are playing again.'],
    [['ana_7'], 'ana_7 is playing again.'],
  ])('writes a name as its player does: %j', async (players, words) => {
    const nextToWatch = () => Promise.resolve('g2')
    await renderInRouter(
      <WatchNext api={{ nextToWatch }} game="g1" players={players} onFound={() => undefined} />,
    )
    expect(await screen.findByText(words)).toBeVisible()
  })
})
