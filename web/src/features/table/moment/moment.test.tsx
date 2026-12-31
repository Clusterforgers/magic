// Goal: every seat sees a die landing on its result, and a coin turning over to its side with the call and whether it won, when a public roll or flip arrives (a still result under reduced motion); a moment goes by its timer, Dismiss, Escape or the viewer's next answer or a mouse press on a board once it has stood long enough to be read, leaves the controls of a phone on its side free, and goes on a touch screen also by a press beside it (which does nothing else on a board, and still acts on an answer), the cards a question of the viewer just showed them make no window, and the log names who rolled.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { CoinSide, Event } from '@/protocol/generated'
import { batchOf } from '@/test-utils/batches'
import { removeFakeClock, installFakeClock } from '@/test-utils/fakeClock'
import { forgetSwallowed } from '@/lib/swallow'
import { renderTable } from '@/test-utils/tableHarness'
import { applyBatchToStore } from '../dev/applyBatch'
import { CONTROLS_SHORT_PX } from '../layout'
import type { Viewport } from '../layout'
import { COIN_FLIP_MS, LEAST_MS, ROLL_MS } from './moments'

beforeEach(installFakeClock)
afterEach(removeFakeClock)

function rolled(event: Event, viewport?: Viewport) {
  const table = renderTable({ seats: 2, options: { effects: true, ...(viewport && { viewport }) } })
  const state = table.store.getState()
  const view = state.view
  if (view === null) throw new Error('no view')
  act(() => {
    const batch = batchOf(view, { from_seq: state.seq ?? 0, events: [{ Public: event }] })
    // A batch that changes nothing in the view is not told apart from a decision, so the turn moves on.
    batch.table.turn.number += 1
    applyBatchToStore(table.store, batch)
  })
  return table
}

const ROLLS: readonly [Event, RegExp][] = [
  [{ DieRolled: { player: 1, sides: 20, result: 17 } }, /rolls a d20/],
  [{ ManualRolled: { player: 0, kind: { Die: { sides: 6 } }, result: 4 } }, /^You roll a d6/],
]

describe('the moment of a die', () => {
  it.each(ROLLS)('%j shows a panel that goes after its time', (event, title) => {
    rolled(event)
    expect(screen.getByRole('region', { name: title })).toHaveAttribute('data-kind', 'roll')
    act(() => void vi.advanceTimersByTime(ROLL_MS + 10))
    expect(screen.queryByRole('region', { name: title })).toBeNull()
  })

  it.each(ROLLS)('%j ends with Escape', (event, title) => {
    rolled(event)
    fireEvent.keyDown(document, { key: 'Escape' })
    expect(screen.queryByRole('region', { name: title })).toBeNull()
  })

  it.each(ROLLS)('%j ends with Dismiss', (event, title) => {
    rolled(event)
    fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
    expect(screen.queryByRole('region', { name: title })).toBeNull()
  })
})

describe('where a moment stands', () => {
  it.each([
    ['a phone on its side', { width: 844, height: 390 }, CONTROLS_SHORT_PX + 8],
    ['an upright phone', { width: 390, height: 844 }, 0],
  ])('on %s it leaves the controls free', (_, viewport, right) => {
    rolled(ROLLS[0]?.[0] as Event, viewport)
    const stand = document.querySelector<HTMLElement>('[data-slot="moments"]')
    expect(stand?.style.right ?? '').toBe(right === 0 ? '' : `${right}px`)
  })
})

describe('a press beside a moment', () => {
  const [event, title] = ROLLS[0] as (typeof ROLLS)[number]
  const touch = (on: boolean): void => {
    vi.stubGlobal('matchMedia', (query: string) => ({
      matches: on && query === '(pointer: coarse)',
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }))
  }
  const press = (on: Element): boolean => {
    fireEvent.pointerDown(on)
    const heard = vi.fn()
    on.addEventListener('click', heard, { once: true })
    fireEvent.pointerUp(on)
    fireEvent.click(on)
    return heard.mock.calls.length > 0
  }
  const at = (selector: string): Element => {
    const found = document.querySelector(selector)
    if (found === null) throw new Error(`no ${selector}`)
    return found
  }
  afterEach(() => {
    forgetSwallowed()
    vi.unstubAllGlobals()
  })

  it.each([
    ['on a card of a board', '[data-area="own"] button[data-object-id]', true, false],
    ['on a card of the hand', '[data-region="hand"] button[data-object-id]', true, true],
    ['on the bar', '[data-region="bar"] button', true, true],
    ['on the moment itself', '[data-slot="moment-title"]', false, true],
  ])('%s of a touch screen', (_, selector, ends, acts) => {
    touch(true)
    rolled(event)
    expect(press(at(selector))).toBe(acts)
    expect(screen.queryByRole('region', { name: title }) === null).toBe(ends)
  })

  it.each([
    ['a board', '[data-area="own"] button[data-object-id]', true],
    ['the bar', '[data-region="bar"] button', false],
  ])('on %s with a mouse ends it once it is read: %s', (_, selector, ends) => {
    vi.spyOn(performance, 'now').mockImplementation(() => Date.now())
    touch(false)
    rolled(event)
    expect(press(at(selector))).toBe(true)
    act(() => void vi.advanceTimersByTime(LEAST_MS - 10))
    expect(screen.queryByRole('region', { name: title })).not.toBeNull()
    act(() => void vi.advanceTimersByTime(20))
    expect(screen.queryByRole('region', { name: title }) === null).toBe(ends)
    vi.restoreAllMocks()
  })

  it('leaves it standing with a mouse, which has room beside it to play', () => {
    touch(false)
    rolled(event)
    expect(press(at('[data-area="own"] button[data-object-id]'))).toBe(true)
    expect(screen.getByRole('region', { name: title })).toBeInTheDocument()
  })
})

describe('an answer of the viewer', () => {
  const [event, title] = ROLLS[0] as (typeof ROLLS)[number]
  const shown = (): boolean => screen.queryByRole('region', { name: title }) !== null
  const wait = (ms: number): void => act(() => void vi.advanceTimersByTime(ms))
  // The fake clock leaves the browser's running clock alone, which the moments read.
  beforeEach(() => void vi.spyOn(performance, 'now').mockImplementation(() => Date.now()))
  afterEach(() => void vi.restoreAllMocks())

  it.each([
    ['at once', 0, LEAST_MS],
    ['before it is read', LEAST_MS / 2, LEAST_MS / 2],
    ['after it is read', LEAST_MS + 100, 0],
  ])('%s leaves it standing until it has stood long enough, and no longer', (_, before, left) => {
    const { store } = rolled(event)
    wait(before)
    act(() => store.setState({ answered: { Priority: 'Pass' } }))
    expect(shown()).toBe(left > 0)
    if (left > 0) {
      wait(left - 10)
      expect(shown()).toBe(true)
      wait(20)
      expect(shown()).toBe(false)
    }
  })

  it.each([
    ['DeclareAttackers', LEAST_MS],
    ['DeclareBlockers', LEAST_MS],
    ['ChooseCards', LEAST_MS],
    ['Priority', ROLL_MS],
  ] as const)('a question of the kind %s leaves it standing for %i ms', (asks, stands) => {
    const { store } = rolled(event)
    const { pending } = store.getState()
    if (pending === null) throw new Error('no question')
    const kind = {
      DeclareAttackers: { DeclareAttackers: { attackers: [] } },
      DeclareBlockers: { DeclareBlockers: { blockers: [] } },
      ChooseCards: { ChooseCards: { source: 1, from: [1, 2], min: 1, max: 1 } },
      Priority: pending.decision.kind,
    }[asks]
    act(() =>
      store.setState({
        pending: { ...pending, id: pending.id + 1, decision: { ...pending.decision, kind } },
      }),
    )
    wait(stands - 10)
    expect(shown()).toBe(true)
    wait(20)
    expect(shown()).toBe(false)
  })

  it('given before it came leaves it its whole time', () => {
    const { store } = rolled(event)
    act(() => store.setState({ answered: null }))
    wait(ROLL_MS - 10)
    expect(shown()).toBe(true)
  })
})

describe("a reveal of the viewer's own cards", () => {
  it.each([
    ['after a question about them', 'ChooseCards', false],
    ['after priority', 'Priority', true],
  ] as const)('%s', (_, asks, stands) => {
    const table = renderTable({ seats: 2, options: { effects: true } })
    const state = table.store.getState()
    const { pending, view } = state
    const own = view?.objects.find((object) => object.owner === 0 && object.zone === 'Battlefield')
    if (view === null || pending === null || own === undefined) throw new Error('no question')
    const kind =
      asks === 'Priority'
        ? pending.decision.kind
        : { ChooseCards: { source: own.id, from: [own.id], min: 0, max: 1 } }
    act(() =>
      table.store.setState({
        pending: { ...pending, id: pending.id + 1, decision: { ...pending.decision, kind } },
      }),
    )
    act(() => {
      const batch = batchOf(view, {
        from_seq: state.seq ?? 0,
        events: [{ Public: { Revealed: { player: 0, cards: [own.id] } } }],
      })
      batch.table.turn.number += 1
      applyBatchToStore(table.store, batch)
    })
    expect(screen.queryByRole('region', { name: 'You reveal' }) !== null).toBe(stands)
  })
})

describe('a reveal that comes with a question', () => {
  it.each([
    ['about the very cards is left out', true, false],
    ['about other cards stands', false, true],
  ] as const)('%s', (_, same, stands) => {
    const table = renderTable({ seats: 2, options: { effects: true } })
    const state = table.store.getState()
    const { pending, view } = state
    const [first, second] = (view?.objects ?? []).filter((object) => object.zone === 'Battlefield')
    if (view === null || pending === null || first === undefined || second === undefined)
      throw new Error('no question')
    const batch = batchOf(view, {
      from_seq: state.seq ?? 0,
      events: [{ Public: { Revealed: { player: 1, cards: [first.id] } } }],
    })
    batch.table.turn.number += 1
    const from = [same ? first.id : second.id]
    act(() =>
      table.store.setState({
        pending: {
          ...pending,
          id: pending.id + 1,
          decision: {
            ...pending.decision,
            kind: { ChooseCards: { source: first.id, from, min: 1, max: 1 } },
          },
        },
      }),
    )
    act(() => void applyBatchToStore(table.store, batch))
    expect(screen.queryByRole('region', { name: /reveals$/ }) !== null).toBe(stands)
  })
})

const flipped = (call: CoinSide, side: CoinSide): Event => ({
  CoinFlipped: { player: 1, won: call === side, call, side },
})

describe('the moment of a coin', () => {
  afterEach(() => void vi.unstubAllGlobals())

  it.each([
    ['Heads', 'Heads', 'wins'],
    ['Heads', 'Tails', 'loses'],
    ['Tails', 'Heads', 'loses'],
    ['Tails', 'Tails', 'wins'],
  ] as const)('called %s, it turns, lands on %s and the caller %s', (call, side, result) => {
    rolled(flipped(call, side))
    const panel = screen.getByRole('region', { name: /flips a coin/ })
    expect(panel).toHaveAttribute('data-kind', 'coin')
    const coin = panel.querySelector('[data-slot="coin"]')
    expect(coin).toHaveAttribute('data-side', side)
    expect(coin).not.toHaveAttribute('data-landed')
    expect(panel).toHaveTextContent(`Called ${call.toLowerCase()}`)
    expect(panel).not.toHaveTextContent(result)
    act(() => void vi.advanceTimersByTime(COIN_FLIP_MS + 10))
    expect(coin).toHaveAttribute('data-landed')
    expect(panel.querySelector('[data-slot="coin-side"]')).toHaveTextContent(side)
    expect(panel).toHaveTextContent(`Called ${call.toLowerCase()} · ${result}`)
    act(() => void vi.advanceTimersByTime(ROLL_MS))
    expect(screen.queryByRole('region', { name: /flips a coin/ })).toBeNull()
  })

  it('under reduced motion shows the side at once and does not turn', () => {
    vi.stubGlobal('matchMedia', (query: string) => ({
      media: query,
      matches: query.includes('prefers-reduced-motion: reduce'),
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }))
    rolled(flipped('Tails', 'Heads'))
    const panel = screen.getByRole('region', { name: /flips a coin/ })
    const coin = panel.querySelector('[data-slot="coin"]')
    expect(coin).toHaveAttribute('data-still')
    expect(coin).toHaveAttribute('data-landed')
    expect(panel).toHaveTextContent('Called tails · loses')
  })

  it('a coin flipped by hand has no call', () => {
    rolled({ ManualRolled: { player: 0, kind: { Coin: {} }, result: 2 } })
    const panel = screen.getByRole('region', { name: /^You flip a coin/ })
    expect(panel.querySelector('[data-slot="coin-call"]')).toBeNull()
    act(() => void vi.advanceTimersByTime(COIN_FLIP_MS + 10))
    expect(panel.querySelector('[data-slot="coin-side"]')).toHaveTextContent('Tails')
  })
})
