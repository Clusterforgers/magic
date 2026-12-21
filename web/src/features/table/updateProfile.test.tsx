// Goal: the cost of one game update on a crowded table as React's Profiler sees the whole table (4 seats and 12 seats of 40 permanents, on a real session): a tap, the turn moving on and an answer commit the table once and a decision arriving at most twice (its question's words come in a deferred commit of their own), no update sets off a nested one, the cards wear a decision's marks from its first commit and lose them in the answer's, and `MTG_PROFILE=1` prints the commits, the rendered and whole-tree milliseconds and the thread's CPU milliseconds of each kind of update (docs/performance.md, Profile).
import { act, render } from '@testing-library/react'
import { Profiler } from 'react'
import type { ProfilerOnRenderCallback } from 'react'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { GameContextValue } from '@/features/game/gameContext'
import type { EventBatch, ServerMessage, StateView } from '@/protocol/generated'
import { batchOf, clone, must, tableOf, withTapped } from '@/test-utils/batches'
import { cpuMs } from '@/test-utils/cpuTime'
import { pass, priorityDecision, startSession } from '@/test-utils/harness'
import { TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { fixtureLookup } from './dev/devGame'
import { buildFixture } from './dev/fixture'
import { GameTable } from './GameTable'
import { TableOptionsContext } from './tableOptions'

/** What the Profiler saw over one update. */
interface Cost {
  commits: number
  /** The phase of each commit: `update`, or `nested-update` for one a layout effect set off. */
  phases: string[]
  /** The cards wearing a prompt's mark (`data-highlight`) as each commit left the page. */
  marked: number[]
  /** Milliseconds rendering the components that rendered. */
  rendered: number
  /** Milliseconds a render of the whole table would take without memoisation, at its last commit. */
  whole: number
  cpu: number
}

const seen = { commits: 0, phases: [] as string[], marked: [] as number[], rendered: 0, whole: 0 }
const fresh = () => ({ commits: 0, phases: [], marked: [], rendered: 0, whole: 0 })
const onRender: ProfilerOnRenderCallback = (_id, phase, actual, base) => {
  seen.commits += 1
  seen.phases = [...seen.phases, phase]
  seen.marked = [...seen.marked, document.querySelectorAll('[data-highlight]').length]
  seen.rendered += actual
  seen.whole = base
}

/** The table on a real session fed a Snapshot of `seats` seats of 40 permanents, inside a Profiler. */
function mount(seats: number) {
  const fixture = buildFixture({ seats })
  const h = startSession()
  h.join(0, seats)
  act(() => h.deliver({ type: 'Snapshot', seq: 1, state: fixture.view }))
  const value: GameContextValue = { game: 'test-game', session: h.session, lookup: fixtureLookup(fixture) }
  render(
    <Profiler id="table" onRender={onRender}>
      <GameContext value={value}>
        <TableOptionsContext value={{ viewport: TEST_VIEWPORT, mode: 'grid' }}>
          <GameTable />
        </TableOptionsContext>
      </GameContext>
    </Profiler>,
  )
  const view = (): StateView => must(h.state().view)
  /** Delivers `message` and returns what the Profiler and the thread's clock saw of it. */
  const measure = (message: ServerMessage): Cost => {
    Object.assign(seen, fresh())
    const cpu = cpuMs(() => act(() => h.deliver(message)))
    return { ...seen, cpu }
  }
  /** A batch whose table is the current one, as the server sends it. */
  const batch = (over: Partial<EventBatch>): ServerMessage => ({
    type: 'Events',
    ...batchOf(view(), { from_seq: must(h.state().seq), ...over }),
  })
  return { h, view, measure, batch }
}

/** One run of updates: a tap, the turn moving on, a decision arriving and being answered, by name. */
function run(seats: number): Map<string, Cost> {
  const { h, view, measure, batch } = mount(seats)
  const costs = new Map<string, Cost>()
  const land = must(
    view().objects.find(
      (object) =>
        object.controller === 1 && object.types.includes('Land') && object.permanent?.tapped === false,
    ),
  )
  costs.set(
    'tap',
    measure(
      batch({
        events: [{ Public: { PermanentTapped: { object: land.id } } }],
        objects: [withTapped(land, true)],
      }),
    ),
  )
  const table = clone(tableOf(view()))
  table.turn = { ...table.turn, step: 'CombatDamage' }
  costs.set('step', measure(batch({ events: [{ Public: { StepBegan: { step: 'CombatDamage' } } }], table })))
  costs.set('decision', measure(priorityDecision(7)))
  Object.assign(seen, fresh())
  const cpu = cpuMs(() => act(() => h.session.answer(pass)))
  costs.set('answer', { ...seen, cpu })
  return costs
}

describe('one update of a crowded table', () => {
  it.each([4, 12])(
    'commits the table of %i seats once per batch or answer and at most twice per decision, with no nested update',
    (seats) => {
      const costs = run(seats)
      if (process.env.MTG_PROFILE === '1') {
        for (const [kind, cost] of costs)
          console.log(
            `${seats} seats ${kind}: ${cost.commits} commits (${cost.phases.join(', ')}), ${cost.rendered.toFixed(1)} ms rendered of ${cost.whole.toFixed(1)} ms whole, ${cost.cpu.toFixed(1)} CPU ms`,
          )
      }
      for (const [kind, cost] of costs) {
        expect(cost.phases, kind).not.toContain('nested-update')
        expect(cost.commits, kind).toBeLessThanOrEqual(kind === 'decision' ? 2 : 1)
      }
      // No frame shows the cards without the decision's marks, or with them once it is answered.
      const before = must(costs.get('step')).marked
      expect(must(costs.get('decision')).marked[0]).toBeGreaterThan(must(before[0]))
      expect(must(costs.get('answer')).marked).toEqual(before)
    },
  )
})
