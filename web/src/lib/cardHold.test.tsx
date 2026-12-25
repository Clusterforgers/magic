// Goal: a finger that rests on an element for the hold time calls once and its closing click is swallowed, while a short press, a drift, a cancelled press, a mouse and a pen act as a plain press; only a finger's long press keeps the browser's own menu shut.
import { act, createEvent, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { forgetHold, HOLD_DRIFT_PX, HOLD_MS, useCardHold } from './cardHold'

const onHold = vi.fn()
const onClick = vi.fn()

function Probe() {
  return (
    <button type="button" {...useCardHold(onHold)} onClick={onClick}>
      card
    </button>
  )
}
const card = (): HTMLElement => screen.getByRole('button')
const down = (pointerType: string): void =>
  void fireEvent.pointerDown(card(), { pointerType, clientX: 20, clientY: 20 })
const wait = (ms: number): void => act(() => void vi.advanceTimersByTime(ms))

beforeEach(() => {
  vi.useFakeTimers()
  vi.clearAllMocks()
  render(<Probe />)
})
afterEach(() => vi.useRealTimers())

describe('useCardHold', () => {
  it.each([
    ['a held finger', 'touch', HOLD_MS + 1, 0, 1, 0],
    ['a held finger that trembles', 'touch', HOLD_MS + 1, HOLD_DRIFT_PX - 1, 1, 0],
    ['a tap', 'touch', HOLD_MS - 1, 0, 0, 1],
    ['a finger that drifts', 'touch', HOLD_MS + 1, HOLD_DRIFT_PX + 1, 0, 1],
    ['a held mouse', 'mouse', HOLD_MS * 2, 0, 1, 0],
    ['a click of the mouse', 'mouse', HOLD_MS - 1, 0, 0, 1],
    ['a mouse that drags', 'mouse', HOLD_MS + 1, HOLD_DRIFT_PX + 1, 0, 1],
    ['a held pen', 'pen', HOLD_MS * 2, 0, 1, 0],
  ])('%s', (_name, pointer, ms, drift, holds, clicks) => {
    down(pointer)
    fireEvent.pointerMove(card(), { pointerType: pointer, clientX: 20 + drift, clientY: 20 })
    wait(ms)
    fireEvent.pointerUp(card(), { pointerType: pointer })
    fireEvent.click(card())
    expect(onHold).toHaveBeenCalledTimes(holds)
    expect(onClick).toHaveBeenCalledTimes(clicks)
  })

  it('is no hold once a drag has started, however slowly', () => {
    down('mouse')
    act(forgetHold)
    wait(HOLD_MS * 2)
    expect(onHold).not.toHaveBeenCalled()
    down('mouse')
    wait(HOLD_MS + 1)
    expect(onHold).toHaveBeenCalledTimes(1)
  })

  it('takes the next tap after a hold', () => {
    down('touch')
    wait(HOLD_MS + 1)
    fireEvent.pointerUp(card(), { pointerType: 'touch' })
    fireEvent.click(card())
    down('touch')
    fireEvent.pointerUp(card(), { pointerType: 'touch' })
    fireEvent.click(card())
    expect(onClick).toHaveBeenCalledTimes(1)
  })

  it('does nothing once the browser takes the finger for a scroll', () => {
    down('touch')
    fireEvent.pointerCancel(card(), { pointerType: 'touch' })
    wait(HOLD_MS * 2)
    expect(onHold).not.toHaveBeenCalled()
  })

  it.each([
    ['touch', true],
    ['mouse', false],
  ])('the menu of the browser under a %s is kept shut: %s', (pointerType, shut) => {
    down(pointerType)
    const event = createEvent.contextMenu(card())
    fireEvent(card(), event)
    expect(event.defaultPrevented).toBe(shut)
  })
})
