/** The viewer's cards loop: the Loop question of the dev table, `?prompt=loop`, and `?prompt=loop-draw` for a loop that never ends by itself. */
import type { PendingDecision } from '@/play/store'
import type { LoopOptions } from '@/protocol/generated'
import type { Fixture } from './fixture'

const POLYRAPTOR: LoopOptions = {
  cards: ['Polyraptor', 'Where Ancients Tread'],
  per_iteration: {
    tokens: [{ controller: 0, name: 'Polyraptor', count: 1 }],
    life: [{ player: 1, change: -5 }],
  },
  mandatory: false,
  bounded: false,
  max: 10_000,
  asked: 0,
  can_draw: false,
}

const looped =
  (over: Partial<LoopOptions>) =>
  (fixture: Fixture): PendingDecision => ({
    id: 1,
    decision: { player: fixture.view.viewer, kind: { Loop: { ...POLYRAPTOR, ...over } } },
  })

/** The decisions of the scene, by `?prompt=` name. */
export const LOOP_PROMPTS: Record<string, (fixture: Fixture) => PendingDecision> = {
  loop: looped({}),
  'loop-draw': looped({ mandatory: true, can_draw: true, max: 500 }),
}
