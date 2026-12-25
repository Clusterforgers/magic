// Goal: a list of cards to read the server is still judging (`judging`) is shown at once, says how many cards are still checked and is read again every JUDGING_RETRY_MS until it is whole: the review queue keeps the cards on show in their places and adds the new ones, the bulk list checks the new ones and leaves the others as the reader set them, and the count of cards to read follows; a whole list is read once and a failed re-read keeps the list shown.
import { act, fireEvent, renderHook, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { BulkReadView } from '@/features/bulk-reads/BulkReadView'
import { BULK_CARDS, fixtureBulkReadsApi } from '@/features/bulk-reads/dev/fixture'
import { JUDGING_RETRY_MS } from '@/features/precons/usePrecons'
import type { BulkReads, ReadQueue } from '@/protocol/generated'
import { renderInRouter } from '@/test-utils/router'
import { READ_QUEUE, fixtureReadsApi } from './dev/fixture'
import { ReadPage } from './ReadPage'
import { useToReadCount } from './useToReadCount'

/** A call that answers with the next of `answers`, then the last one again. */
function answering<T>(...answers: (T | Error)[]) {
  let at = 0
  return vi.fn(async (): Promise<T> => {
    const answer = answers[Math.min(at, answers.length - 1)] as T | Error
    at += 1
    if (answer instanceof Error) throw answer
    return answer
  })
}

/** The fixture's queue with the cards at `places`, `judging` more on the way. */
const queued = (places: number[], judging: number): ReadQueue => ({
  title: '',
  cards: places.map((at) => ({
    ...(READ_QUEUE.cards[at] as ReadQueue['cards'][number]),
    in_decks: true,
    state: 'pending',
  })),
  judging,
})

const later = () => act(() => vi.advanceTimersByTimeAsync(JUDGING_RETRY_MS))

const signedIn = createAuthStore({
  api: { ...offlineAccounts, myGames: async () => [] },
  initial: { status: 'signed-in', user: { id: 'ada', username: 'Ada_L', is_admin: false } },
})

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
})

afterEach(() => {
  vi.useRealTimers()
})

describe('a list the server is still judging', () => {
  it('grows the review queue behind the cards on show', async () => {
    const queue = answering(queued([1], 2), queued([0, 1, 2], 0))
    const bulk = { ...fixtureBulkReadsApi({ empty: true }) }
    await renderInRouter(
      <AuthContext value={signedIn}>
        <ReadPage target={null} api={{ ...fixtureReadsApi(), queue }} bulk={bulk} />
      </AuthContext>,
    )
    expect(await screen.findByText(/Still checking 2 more cards/)).toBeInTheDocument()
    const names = () => {
      const found = screen
        .getAllByRole('button')
        .map((button) => READ_QUEUE.cards.find((card) => button.textContent?.includes(card.name))?.name)
      return [...new Set(found.filter((name) => name !== undefined))]
    }
    const [first, second, third] = READ_QUEUE.cards.map((card) => card.name)
    expect(names()).toEqual([second])
    await later()
    await waitFor(() => expect(names()).toEqual([second, first, third]))
    expect(screen.queryByText(/Still checking/)).toBeNull()
  })

  it('keeps the queue on show when reading it again fails', async () => {
    const queue = answering(queued([1], 2), new Error('away'))
    await renderInRouter(
      <AuthContext value={signedIn}>
        <ReadPage target={null} api={{ ...fixtureReadsApi(), queue }} />
      </AuthContext>,
    )
    await screen.findByText(/Still checking 2 more cards/)
    await later()
    expect(queue).toHaveBeenCalledTimes(2)
    expect(screen.queryByText('The cards could not be loaded')).toBeNull()
  })

  it('asks again until the queue is whole, then stops', async () => {
    const queue = answering(queued([1], 1), queued([0, 1], 0))
    const { result } = renderHook(() => useToReadCount('ada', { queue }))
    await waitFor(() => expect(result.current).toBe(1))
    await later()
    await waitFor(() => expect(result.current).toBe(2))
    await later()
    await later()
    expect(queue).toHaveBeenCalledTimes(2)
  })

  it('checks the new cards of the bulk list and leaves the others as set', async () => {
    const whole = await fixtureBulkReadsApi().list()
    const part: BulkReads = { ...whole, cards: whole.cards.slice(0, 1), judging: 3 }
    const list = answering(part, whole)
    await renderInRouter(<BulkReadView api={{ ...fixtureBulkReadsApi(), list }} />)
    expect(await screen.findByText(/Still checking 3 more cards/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('checkbox'))
    await later()
    await waitFor(() => expect(screen.getAllByRole('checkbox')).toHaveLength(BULK_CARDS.length))
    const checked = screen.getAllByRole('checkbox').filter((box) => (box as HTMLInputElement).checked)
    expect(checked).toHaveLength(BULK_CARDS.length - 1)
    expect(screen.queryByText(/Still checking/)).toBeNull()
    await later()
    expect(list).toHaveBeenCalledTimes(2)
  })
})
