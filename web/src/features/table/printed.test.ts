/** Goal: the printed values of a card are read once for all its copies, and one failed read is not the last word on the card. */
import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { CardDetail, ObjectView } from '@/protocol/generated'
import { RETRY_MS, setDetailFetcher, usePrinted } from './printed'

const bear = {
  id: 1,
  zone: 'Battlefield',
  identity: { oracle_id: 'bear' },
} as unknown as ObjectView
const detail = { faces: [{ name: 'Bear', power: '2', toughness: '2' }] } as unknown as CardDetail

describe('usePrinted', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('reads a card once for every copy', async () => {
    const fetcher = vi.fn(() => Promise.resolve(detail))
    setDetailFetcher(fetcher)
    const copies = [1, 2, 3].map((id) => renderHook(() => usePrinted({ ...bear, id })))
    await act(() => vi.advanceTimersByTimeAsync(0))
    for (const copy of copies) expect(copy.result.current).toMatchObject({ power: '2', toughness: '2' })
    expect(fetcher).toHaveBeenCalledTimes(1)
  })

  it.each([1, 3])('asks again after %i failed reads, and not before a while has passed', async (failures) => {
    const fetcher = vi.fn(() => Promise.resolve(detail))
    for (let n = 0; n < failures; n += 1) fetcher.mockRejectedValueOnce(new Error('offline'))
    setDetailFetcher(fetcher)
    const { result, rerender } = renderHook(() => usePrinted(bear))
    for (let n = 1; n <= failures; n += 1) {
      await act(() => vi.advanceTimersByTimeAsync(0))
      expect(result.current).toBe('unavailable')
      rerender()
      expect(fetcher).toHaveBeenCalledTimes(n)
      await act(() => vi.advanceTimersByTimeAsync(RETRY_MS))
    }
    expect(result.current).toMatchObject({ power: '2', toughness: '2' })
  })
})
