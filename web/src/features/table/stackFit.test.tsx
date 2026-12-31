// Goal: the stack chips settle on one count in every layout, without the render loop that blanks a game page (React #185): the measure gives the same answer whether or not the "+N more" button shows and whatever count it shows, a hidden chip keeps the box it has on show, the ghost of an item that just left fades over the chip that followed it and takes no room from the chips, at two and four seats on a phone or desktop strip, and two counts whose layouts measure each other settle on the smaller.
import { act, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { clone, must } from '@/test-utils/batches'
import { card } from '@/test-utils/cards'
import { FakeTimers } from '@/test-utils/fakes'
import { guardRenderLoops } from '@/test-utils/renderLoopGuard'
import { renderTable } from '@/test-utils/tableHarness'
import { withCrowd } from './dev/crowdScene'
import { buildFixture } from './dev/fixture'
import { FxContext } from './fx/hooks'
import { createFx } from './fx/store'
import { MARK_MS } from './fx/model'
import { StackChips } from './StackChips'

/** Every chip is this wide; the top chip's "Always pass this trigger" button adds `PASS_PX`. */
const CHIP_PX = 100
const PASS_PX = 32
const MORE_PX = 80

/** Stands in for the browser's observer, so a test can say when the list was resized. */
class FakeObserver {
  static all = new Set<FakeObserver>()
  readonly callback: ResizeObserverCallback
  constructor(callback: ResizeObserverCallback) {
    this.callback = callback
    FakeObserver.all.add(this)
  }
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {
    FakeObserver.all.delete(this)
  }
}

/** The room the list has, given whether the "+N more" button shows; set by each test. */
let roomOf: (more: boolean) => number = () => 0
/** The width of the "+N more" button for the digits of its count; one width unless a test sets it. */
let moreOf: (digits: number) => number = () => MORE_PX

/** The digits of the count on the "+N more" button, 0 while it does not show. */
const digits = (): number =>
  document.querySelector('[data-slot="stack-more-count"]')?.textContent?.length ?? 0

/** Lays the list out as the strip would: the chips side by side, an auto-pass button widening its chip. */
function fakeBoxes(): void {
  const more = (): boolean => document.querySelector('[data-slot="stack-more"]') !== null
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.tagName === 'OL' ? roomOf(more()) : 0
  })
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.dataset['slot'] === 'stack-more') return new DOMRect(roomOf(true), 0, moreOf(digits()), 28)
    if (this.dataset['slot'] === 'stack-more-count')
      return new DOMRect(0, 0, moreOf(digits()) - moreOf(0), 20)
    if (this.tagName !== 'LI') return new DOMRect(0, 0, 0, 28)
    const width = (item: Element): number =>
      CHIP_PX + (item.querySelector('[data-slot="auto-pass"]') === null ? 0 : PASS_PX)
    const items = [...(this.parentElement?.children ?? [])]
    const right = items.slice(0, items.indexOf(this) + 1).reduce((sum, item) => sum + width(item), 0)
    return new DOMRect(right - width(this), 0, width(this), 28)
  })
}

const list = () => screen.getByRole('list', { name: 'Spells on the stack, top first' })
/** The chips on show: every item but the hidden ones (a ghost is `aria-hidden` but drawn). */
const shown = (): number =>
  within(list())
    .getAllByRole('listitem', { hidden: true })
    .filter((item) => item.getAttribute('aria-hidden') !== 'true' || item.hasAttribute('data-stack-ghost'))
    .length
const more = (): string | null =>
  screen.queryByRole('button', { name: /more on the stack/ })?.textContent.replace(/:.*/, '') ?? null

/** Runs `draw` under a render-loop guard of its own and returns the loops React reported. */
function loopsOf(draw: () => void): string[] {
  const guard = guardRenderLoops({ keep: true })
  try {
    draw()
    return guard.take()
  } finally {
    guard.restore()
  }
}

beforeEach(() => {
  vi.stubGlobal('ResizeObserver', FakeObserver)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  FakeObserver.all.clear()
  moreOf = () => MORE_PX
})

/** Tells every observer that the list was resized. */
function resized(): void {
  act(() => {
    for (const observer of FakeObserver.all) observer.callback([], observer as unknown as ResizeObserver)
  })
}

describe('the count of chips on show', () => {
  it.each<[string, (more: boolean) => number, number, string | null]>([
    // Three chips fit beside the button but not without it (the strip keeps more room while chips are folded), so
    // each count measures the other.
    ['the strip has more room beside the button than without it', (on) => (on ? 330 : 250), 2, '+1 more'],
    // The button takes its room from the list: the chips fold until they fit beside it.
    ['the button takes its room from the list', (on) => (on ? 170 : 250), 1, '+2 more'],
    ['every chip fits with room to spare', (on) => (on ? 400 : 480), 3, null],
  ])('settles when %s', (_case, room, count, label) => {
    roomOf = room
    fakeBoxes()
    expect(loopsOf(() => renderTable({ seats: 4, ui: <StackChips /> }))).toEqual([])
    expect(shown()).toBe(count)
    expect(more()).toBe(label)
  })

  it('unfolds when the strip widens so that every chip fits the room the button leaves', async () => {
    roomOf = (on) => (on ? 150 : 230)
    fakeBoxes()
    renderTable({ seats: 4, ui: <StackChips /> })
    expect(shown()).toBe(1)
    // A later task widens the strip: three chips fit without the button, though not beside it.
    await new Promise((resolve) => setTimeout(resolve, 0))
    roomOf = (on) => (on ? 230 : 310)
    resized()
    expect(shown()).toBe(3)
    expect(more()).toBeNull()
  })

  it.each<[string, number | null]>([
    ['drawn at it', null],
    ['shrunk from a wider strip', 600],
    ['grown from a narrower strip', 200],
  ])('folds a strip the same way %s, though a longer count widens the button', async (_case, before) => {
    // Sixteen items in seven chips: the third chip fits beside "+9 more" but not beside the wider "+13 more".
    const room = 385
    let width = before ?? room
    moreOf = (count) => 40 + 10 * count
    roomOf = (on) => (on ? width - moreOf(digits()) : width)
    fakeBoxes()
    const fixture = withCrowd(buildFixture({ seats: 4 }))
    expect(loopsOf(() => renderTable({ fixture, ui: <StackChips /> }))).toEqual([])
    if (before !== null) {
      await new Promise((resolve) => setTimeout(resolve, 0))
      width = room
      resized()
    }
    expect([shown(), more()]).toEqual([2, '+13 more'])
  })

  it('measures a new list of items afresh, even in the burst that settled the last one', () => {
    roomOf = (on) => (on ? 330 : 250)
    fakeBoxes()
    const table = renderTable({ seats: 4, ui: <StackChips /> })
    expect(shown()).toBe(2)
    // In the same task the spells change places and the strip has room for all three.
    roomOf = () => 400
    table.update((state) => {
      const view = clone(must(state.view))
      const cards = must(view.stack.cards).toReversed()
      view.stack = { count: cards.length, cards }
      return { view }
    })
    expect(shown()).toBe(3)
  })

  it.each<[string, number, number]>([
    ['a phone strip at two seats', 2, 2 * CHIP_PX + PASS_PX / 2],
    ['a phone strip at four seats', 4, 2 * CHIP_PX + PASS_PX / 2],
    ['a desktop strip at two seats', 2, 2000],
    ['a desktop strip at four seats', 4, 2000],
  ])(
    'keeps the top chip on show, its auto-pass button too, while the ghost before it fades over it in %s',
    (_case, seats, room) => {
      const fixture = withCrowd(buildFixture({ seats }))
      const timers = new FakeTimers()
      const fx = createFx({ timers, mode: () => 'full' })
      const top = must(fixture.view.stack.cards?.at(-1))
      roomOf = () => room
      fakeBoxes()
      const ui = (
        <FxContext value={fx}>
          <StackChips />
        </FxContext>
      )
      expect(loopsOf(() => renderTable({ fixture, ui }))).toEqual([])
      const folded = [shown(), more()]
      const ghost = { snapshot: card({ id: 9001, kind: 'Ability' }), before: top }
      act(() => fx.play([{ kind: 'resolved', object: 9001, ghost }]))
      // The ghost takes no room: the same chips fold, and it stands over the top chip, which is on show under it.
      expect([shown(), more()]).toEqual(folded)
      const chip = must(document.querySelector(`[data-stack-chip="${top}"]`)?.closest('li'))
      expect(chip).not.toHaveAttribute('aria-hidden')
      expect(chip.querySelector('[data-stack-ghost="9001"]')).toHaveClass('fx-ghost-chip', 'absolute')
      expect(document.querySelectorAll('[data-slot="auto-pass"]')).toHaveLength(1)
      act(() => timers.advance(MARK_MS))
      expect(document.querySelector('[data-stack-ghost]')).toBeNull()
      expect([shown(), more()]).toEqual(folded)
    },
  )

  it('stands the ghost of the last item in the row, where it was', () => {
    const fixture = withCrowd(buildFixture({ seats: 4 }))
    const fx = createFx({ timers: new FakeTimers(), mode: () => 'full' })
    roomOf = () => 2000
    fakeBoxes()
    const ui = (
      <FxContext value={fx}>
        <StackChips />
      </FxContext>
    )
    renderTable({ fixture, ui })
    const ghost = { snapshot: card({ id: 9001, kind: 'Ability' }), before: null }
    act(() => fx.play([{ kind: 'countered', object: 9001, ghost }]))
    const items = within(list()).getAllByRole('listitem', { hidden: true })
    expect(items.at(-1)).toHaveAttribute('data-stack-ghost', '9001')
  })
})
