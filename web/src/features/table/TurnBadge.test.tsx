// Goal: the turn badge measures its words again whenever a part beside them changes its width, so a phase tag that gains its name never leaves half a word of the step in view, and a new step asks for no layout inside its commit.
import { act } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'

/** A `ResizeObserver` that keeps what it watches, since jsdom has no layout. */
class FakeObserver {
  static all = new Set<FakeObserver>()
  readonly watched = new Set<Element>()
  readonly callback: ResizeObserverCallback
  constructor(callback: ResizeObserverCallback) {
    this.callback = callback
    FakeObserver.all.add(this)
  }
  observe(element: Element): void {
    this.watched.add(element)
  }
  unobserve(element: Element): void {
    this.watched.delete(element)
  }
  disconnect(): void {
    FakeObserver.all.delete(this)
  }
}

/** Tells the observers of `element`, and no other, that its size changed. */
const resized = (element: Element): void =>
  act(() => {
    for (const one of FakeObserver.all)
      if (one.watched.has(element)) one.callback([], one as unknown as ResizeObserver)
  })

const TAG = '[data-slot="phase-tag"]'
/** The width of the tag, and of the badge, which stays: it is as wide as its words were with the tag an icon. */
const width = { tag: 36, badge: 236 }

beforeEach(() => {
  width.tag = 36
  vi.stubGlobal('ResizeObserver', FakeObserver)
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const badge = this.getAttribute('data-slot') === 'turn-badge'
    const pill =
      this.closest('[data-slot="turn-badge"]') !== null && this.getAttribute('data-slot') === 'pill'
    // The words the badge measures by, whose turn it is, the round and the step: 60 px each.
    const word = this.parentElement?.getAttribute('aria-hidden') === 'true'
    return DOMRect.fromRect({
      x: pill ? width.tag : 0,
      width: badge ? width.badge : word ? 60 : 0,
      height: 28,
    })
  })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  FakeObserver.all.clear()
})

it('drops a whole piece once the phase tag takes its room', () => {
  renderTable({ fixture: buildFixture({ seats: 4 }) })
  const badge = document.querySelector('[data-slot="turn-badge"]') as HTMLElement
  const dropped = (): number => badge.querySelectorAll('[data-dropped]').length
  const tag = badge.querySelector(TAG) as HTMLElement
  resized(badge)
  expect(dropped()).toBe(0)
  width.tag = 96
  resized(tag)
  expect(dropped()).toBe(1)
  width.tag = 36
  resized(tag)
  expect(dropped()).toBe(0)
})

it('asks for no size while a step is drawn, and measures it once the observer tells', () => {
  const { store } = renderTable({ fixture: buildFixture({ seats: 4 }) })
  const badge = document.querySelector('[data-slot="turn-badge"]') as Element
  const measured = vi.mocked(Element.prototype.getBoundingClientRect)
  const ofBadge = () => measured.mock.contexts.filter((one) => badge.contains(one as Element)).length
  for (const step of ['Draw', 'Main1', 'DeclareAttackers', 'End'] as const) {
    measured.mockClear()
    act(() =>
      store.setState((state) =>
        state.view === null ? {} : { view: { ...state.view, turn: { ...state.view.turn, step } } },
      ),
    )
    expect(ofBadge(), step).toBe(0)
    resized(badge)
    expect(ofBadge(), step).toBeGreaterThan(0)
  }
})
