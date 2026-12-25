// Goal: a phone's table tells once in a browser that holding a card reads it, and never again after a card was held.
import { act, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { HOLD_TIP_KEY, holdTipStore, learnedHold } from './holdTip'
import { renderTable } from '@/test-utils/tableHarness'
import { TOUR_SEEN_KEY } from './tour/tourStore'

const TIP = /Hold a card to read it/

function show({ coarse = true, toured = true, width = 390 } = {}) {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: coarse && query.includes('coarse'),
    media: query,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }))
  if (toured) localStorage.setItem(TOUR_SEEN_KEY, 'seen')
  return renderTable({ seats: 2, options: { tour: true, viewport: { width, height: 844 } } })
}

beforeEach(() => {
  localStorage.clear()
  holdTipStore.setState({ told: false })
})
afterEach(() => vi.unstubAllGlobals())

describe('the tip that a card can be held', () => {
  it.each([
    ['a phone after the tour', {}, true],
    ['a phone whose tour runs first', { toured: false }, false],
    ['a narrow window with a mouse', { coarse: false }, false],
    ['a wide touch screen, whose dock has no such line', { width: 1280 }, false],
  ])('is told on %s: %j', (_name, how, told) => {
    show(how)
    expect(screen.queryByText(TIP) !== null).toBe(told)
  })

  it('goes with the first card held and does not come back', () => {
    const first = show()
    expect(screen.getByText(TIP)).toBeInTheDocument()
    act(learnedHold)
    expect(screen.queryByText(TIP)).toBeNull()
    first.unmount()
    show()
    expect(screen.queryByText(TIP)).toBeNull()
  })

  it('is told to nobody who held a card before it came', () => {
    learnedHold()
    expect(localStorage.getItem(HOLD_TIP_KEY)).not.toBeNull()
    show()
    expect(screen.queryByText(TIP)).toBeNull()
  })
})
