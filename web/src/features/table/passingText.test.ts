// Goal: while the server passes for a seat the strip says the reason that is true at that step: no stop there, or an ability the seat always passes, and nothing where a yield or a held stop makes the reason another; in a narrow strip it says it without the step's name, and it never says that the seat could not act.
import { describe, expect, it } from 'vitest'
import type { PlayState } from '@/play/store'
import type { Step, Stop } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { PASSING, passingShort, passingText } from './passingText'
import { buildFixture } from './dev/fixture'
import { STEP_LABEL } from './turnText'
import { indexById } from '@/play/view'

const view = buildFixture({ seats: 4 }).view

/** The state of seat 0 at a step of a seat's turn, over an empty stack or an ability. */
function at(step: Step, active: number, over: Partial<PlayState> = {}, ability = false): PlayState {
  const object = must(view.objects[0])
  const top = {
    ...object,
    id: 9001,
    kind: 'Ability' as const,
    name: 'Soul Warden',
    rules_text: 'You gain 1 life.',
  }
  return {
    view: {
      ...view,
      turn: { ...view.turn, step, active },
      stack: { ...view.stack, cards: ability ? [top.id] : [] },
    },
    objectsById: indexById(ability ? [...view.objects, top] : view.objects),
    seat: 0,
    stops: [],
    yielding: null,
    autoYields: [],
    ...over,
  } as unknown as PlayState
}

describe('why the seat is passed for', () => {
  it.each(Object.keys(STEP_LABEL) as Step[])('names %s, where the seat holds no stop', (step) => {
    for (const active of [0, 1]) {
      const text = passingText(at(step, active))
      expect(text).toContain(`o stop at ${STEP_LABEL[step]}`)
      expect(passingShort(text)).toContain('no stop here'.slice(1))
      expect(`${text} ${passingShort(text)}`).not.toMatch(/nothing|cannot|can't/i)
    }
  })

  it('gives no reason where a stop is held on that side of the turn', () => {
    const stops: Stop[] = [{ side: 'Opponent', step: 'Upkeep', keep: true }]
    expect(passingText(at('Upkeep', 1, { stops }))).toBe(PASSING)
    expect(passingText(at('Upkeep', 0, { stops }))).toContain('o stop at Upkeep')
  })

  it('gives no second reason beside a pass the seat asked for', () => {
    expect(passingText(at('Upkeep', 1, { yielding: 'EndOfTurn' as unknown as PlayState['yielding'] }))).toBe(
      PASSING,
    )
  })

  it('names the ability the seat always passes, and only that one', () => {
    const held = (name: string) =>
      ({ autoYields: [{ name, text: 'You gain 1 life.' }] }) as Partial<PlayState>
    expect(passingText(at('Upkeep', 1, held('Soul Warden'), true))).toBe(
      `${PASSING}: you always pass Soul Warden`,
    )
    expect(passingText(at('Upkeep', 1, held('Soul Warden')))).toContain('o stop at')
    expect(passingText(at('Upkeep', 1, held('Essence Warden'), true))).toContain('o stop at')
  })
})
