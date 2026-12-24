// Goal: the press that answered one question never answers the payment after it: right after an answer the payment's Confirm takes no press for a moment and then does, the second press of a double click on Confirm does nothing, a payment that follows no answer can be confirmed at once, and the pass button waits after a payment and after no other answer.
import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { CARRY_OVER, isRepeatPress, justPaid, noteAnswer, useCarryOver } from './carryOver'

const SESSION = {}

function Confirm({ pay }: { pay: () => void }) {
  const waiting = useCarryOver(SESSION)
  return (
    <button type="button" disabled={waiting} onClick={(event) => (isRepeatPress(event) ? undefined : pay())}>
      Confirm
    </button>
  )
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] })
  vi.advanceTimersByTime(10_000)
})
afterEach(() => vi.useRealTimers())

describe('a final Confirm', () => {
  it.each([
    ['right after the answer', 0, 0],
    ['just inside the wait', CARRY_OVER - 1, 0],
    ['after the wait', CARRY_OVER, 1],
    ['long after', CARRY_OVER * 10, 1],
  ])('%s', (_name, after, pays) => {
    const pay = vi.fn()
    noteAnswer(SESSION)
    render(<Confirm pay={pay} />)
    act(() => vi.advanceTimersByTime(after))
    fireEvent.click(screen.getByRole('button'), { detail: 1 })
    expect(pay).toHaveBeenCalledTimes(pays)
  })

  it.each([
    ['one press', 1, 1],
    ['a key', 0, 1],
    ['the second of a double click', 2, 0],
    ['the third', 3, 0],
  ])('%s', (_name, detail, pays) => {
    const pay = vi.fn()
    render(<Confirm pay={pay} />)
    act(() => vi.advanceTimersByTime(CARRY_OVER))
    fireEvent.click(screen.getByRole('button'), { detail })
    expect(pay).toHaveBeenCalledTimes(pays)
  })
})

describe('the pass button', () => {
  it.each([
    ['waits right after a payment', true, 0, true],
    ['waits just inside', true, CARRY_OVER - 1, true],
    ['is free after the wait', true, CARRY_OVER, false],
    ['never waits after another answer', false, 0, false],
  ])('%s', (_name, paid, after, waits) => {
    const session = {}
    noteAnswer(session, paid)
    vi.advanceTimersByTime(after)
    expect(justPaid(session)).toBe(waits)
  })
})
