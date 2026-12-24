// Goal: everyone at the page of a game reads that the table works on a long move and, if it was given up, that it was taken back; the line goes when the move is done, by itself after a while, and for the seat that reads the refusal instead; it is there in the lobby and at the table.
import { act, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { renderGame } from '@/test-utils/gameHarness'
import { lateJoin } from '@/test-utils/transcripts'
import { TAKEN_BACK_MS } from './WorkingNotice'

const WORKS = /table is working on a long move/i
const TAKEN = /took too long, so it was taken back/i

afterEach(() => void vi.useRealTimers())

describe.each([['the lobby'], ['the table']])('a long move in %s', (where) => {
  async function open() {
    const h = await renderGame()
    h.join()
    if (where === 'the table') h.deliver(lateJoin.raw[1])
    return h
  }

  it('is told and forgotten when it is done', async () => {
    const h = await open()
    expect(screen.queryByText(WORKS)).toBeNull()
    h.deliver({ type: 'Working', stage: 'Started' })
    expect(screen.getByText(WORKS).closest('[role=status]')).not.toBeNull()
    h.deliver({ type: 'Working', stage: 'Done' })
    expect(screen.queryByText(WORKS)).toBeNull()
    expect(screen.queryByText(TAKEN)).toBeNull()
  })

  it('is said to be taken back for a while', async () => {
    const h = await open()
    vi.useFakeTimers()
    h.deliver({ type: 'Working', stage: 'Started' })
    h.deliver({ type: 'Working', stage: 'GaveUp' })
    expect(screen.queryByText(WORKS)).toBeNull()
    expect(screen.getByText(TAKEN)).toBeInTheDocument()
    act(() => void vi.advanceTimersByTime(TAKEN_BACK_MS))
    expect(screen.queryByText(TAKEN)).toBeNull()
  })

  it('shows the refused seat one line, the refusal', async () => {
    const h = await open()
    h.deliver({ type: 'Working', stage: 'GaveUp' })
    h.deliver({ type: 'Error', code: 'Unfinished', message: 'It was taken back. Try something else.' })
    expect(screen.queryByText(TAKEN)).toBeNull()
    expect(screen.getByText('It was taken back. Try something else.')).toBeInTheDocument()
  })
})
