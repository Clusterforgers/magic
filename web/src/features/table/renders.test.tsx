// Goal: a question draws what it changes and nothing beside it: at a crowded table of four seats, on a desktop and on a phone, the components React renders for a question that arrives, one that follows another and one that is answered stay within a bound, no closed dialog, menu of the top bar or shut settings panel is among them, and a card whose mark changes does not draw its badges again.
import { act } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { DecisionKind } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { decisionFor } from '@/test-utils/decisions'
import { commitsOf, drawnIn } from '@/test-utils/renderCount'
import type { Commit } from '@/test-utils/renderCount'
import { renderTable, TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'

const fixture = buildFixture({ seats: 4 })
const foe = must(fixture.view.objects.find((one) => one.zone === 'Battlefield' && one.controller === 1))
const TARGETS: DecisionKind = {
  ChooseTargets: {
    source: foe.id,
    spec: 0,
    legal: [{ Object: { id: foe.id, counter: 0 } }],
    min: 1,
    max: 1,
    can_cancel: true,
  },
}

/** The flow of a spell: what is asked in turn, null for an answer sent. */
const FLOW: [string, DecisionKind | null][] = [
  ['the answer before it', null],
  ['priority', decisionFor('Priority').kind],
  ['priority again', decisionFor('Priority').kind],
  ['the targets', TARGETS],
  ['the payment', decisionFor('PayMana').kind],
  ['priority after it', decisionFor('Priority').kind],
]

/** The most components each step may draw, about a tenth above what it draws. */
const MOST = {
  desktop: [130, 160, 35, 305, 80, 245],
  phone: [130, 160, 36, 425, 165, 235],
}

/** What no question changes. */
const STILL = ['TopBar', 'TableMenu', 'ZoneDialog', 'StopsBar', 'LexiconDialog']

describe('the components a question draws', () => {
  it.each([
    ['desktop', TEST_VIEWPORT],
    ['phone', { width: 390, height: 844 }],
  ] as const)('stay within their bound on a %s', (device, viewport) => {
    const table = renderTable({ fixture, options: { viewport } })
    const drawn = FLOW.map(([step, kind], at): [string, Commit[]] => {
      const pending = kind === null ? null : { id: 100 + at, decision: { player: 0, kind } }
      return [step, commitsOf(() => act(() => table.store.setState({ pending })))]
    })
    if (process.env['MTG_PROFILE'] === '1')
      for (const [step, seen] of drawn)
        console.log(`${device} ${step}: ${seen.map((commit) => drawnIn([commit])).join(' + ')} components`)
    for (const [at, [step, seen]] of drawn.entries()) {
      expect(drawnIn(seen), step).toBeGreaterThan(0)
      expect(drawnIn(seen), step).toBeLessThanOrEqual(must(MOST[device][at]))
      for (const name of STILL) expect([step, name, drawnIn(seen, name)]).toEqual([step, name, 0])
      // The stack's own card is drawn afresh in a step of its own; the fifty on the boards are not.
      for (const name of ['CardForecast', 'ManaStrip']) expect(drawnIn(seen, name), step).toBeLessThan(5)
    }
  })
})
