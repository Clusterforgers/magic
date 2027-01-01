/** Goal: what the others' turns held stands once from the start of the viewer's turn to their first play, in the dock of a phone held upright, else in the strip, gives way to a stack, goes with the first play, names the player beside whom a spectator sits, and is away in a replay; a press on a phone opens the log. */
import { fireEvent, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { NO_ROUND } from '@/play/round'
import type { PlayState } from '@/play/store'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import type { Viewport } from './layout'

const UPRIGHT: Viewport = { width: 390, height: 844 }
const SIDE: Viewport = { width: 844, height: 390 }
const WIDE: Viewport = { width: 1400, height: 900 }
const WORDS = /: −7 life \(\S+'s attack\)\./

/** The start of the turn after a round in which the next seat attacked for 7, over an empty stack. */
function begun(state: PlayState): PlayState {
  const view = must(state.view)
  const why = { seat: 1, card: null }
  const objects = Object.values(state.objectsById)
  return {
    ...state,
    view: { ...view, stack: { count: 0, cards: [] } },
    since: {
      open: true,
      // Nothing of the table is new.
      then: new Map(objects.map((object) => [object.id, { controller: object.controller, size: 99 }])),
      round: { ...NO_ROUND, life: [{ seat: 0, amount: -7, why }] },
    },
  }
}
const all = (selector: string): NodeListOf<Element> => document.querySelectorAll(selector)
const recap = (): string | null => all('[data-slot="recap"]')[0]?.textContent ?? null

describe('the recap of a round', () => {
  it.each([
    ['the dock of a phone', UPRIGHT, 'stack-note'],
    ['the strip of a phone on its side', SIDE, 'strip-stack'],
    ['the strip of a wide table', WIDE, 'strip-stack'],
  ])('stands once in %s until the first play', (_what, viewport, home) => {
    const shown = renderTable({ seats: 4, options: { viewport }, state: begun })
    expect(all('[data-slot="recap"]')).toHaveLength(1)
    expect(all(`[data-slot="${home}"] [data-slot="recap"]`)).toHaveLength(1)
    expect(recap()).toContain('You: ')
    expect(recap()).toMatch(WORDS)
    shown.update((state) => ({ since: { ...must(state.since), open: false } }))
    expect(recap()).toBeNull()
  })

  it.each([UPRIGHT, WIDE])('gives way to a stack and comes back behind it (%o)', (viewport) => {
    const shown = renderTable({ seats: 4, options: { viewport }, state: begun })
    const stack = (count: number) => (state: PlayState) => ({
      view: { ...must(state.view), stack: { count, cards: [] } },
    })
    shown.update(stack(1))
    expect(recap()).toBeNull()
    shown.update(stack(0))
    expect(recap()).toMatch(WORDS)
  })

  it('names the player beside whom a spectator sits', () => {
    renderTable({
      seats: 4,
      options: { viewport: WIDE },
      state: (state) => {
        const next = begun(state)
        return { ...next, pending: null, watchSide: 0, view: { ...must(next.view), spectator: true } }
      },
    })
    expect(recap()).toMatch(WORDS)
    expect(recap()).not.toMatch(/\byou\b/iu)
  })

  it('is away in a replay', () => {
    renderTable({ seats: 4, options: { viewport: WIDE, replay: true }, state: begun })
    expect(recap()).toBeNull()
  })

  it('opens the log at a press', () => {
    renderTable({ seats: 4, options: { viewport: UPRIGHT }, state: begun })
    fireEvent.click(must(all('[data-slot="stack-note"]')[0]))
    expect(screen.getByRole('tab', { name: /Log/, selected: true })).toBeVisible()
  })
})
