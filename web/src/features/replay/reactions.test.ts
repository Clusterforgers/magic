// Goal: a replay shows each reaction once as it walks past its step, those of the step alone after a jump, none on a step back, and never more than a few at once.
import { describe, expect, it } from 'vitest'
import type { ReplayReaction } from '@/protocol/generated'
import { MOST_AT_ONCE, reactionsBetween } from './reactions'

const at = (step: number, emoji = '🔥'): ReplayReaction => ({
  step,
  emoji,
  by: { who: { Seat: 0 }, name: 'Ann' },
})
const SHOWN = [at(2), at(5), at(5, '😂'), at(6), at(30)]

describe('the reactions of a replay', () => {
  it.each([
    ['a step onto them', 4, 5, [5, 5]],
    ['a few steps at once', 4, 7, [5, 5, 6]],
    ['a step past them', 6, 7, []],
    ['a jump past all', 0, 40, []],
    ['a jump onto one', 0, 30, [30]],
    ['a jump back onto some', 30, 5, [5, 5]],
    ['a step back', 7, 6, []],
    ['standing still', 5, 5, []],
  ])('%s', (_, from, to, steps) => {
    expect(reactionsBetween(SHOWN, from, to).map((one) => one.step)).toEqual(steps)
  })

  it('shows each once on a walk from end to end', () => {
    const seen = Array.from({ length: 40 }, (_, step) => reactionsBetween(SHOWN, step, step + 1)).flat()
    expect(seen).toEqual(SHOWN)
  })

  it('shows a few of a crowd', () => {
    const crowd = Array.from({ length: 50 }, () => at(3))
    expect(reactionsBetween(crowd, 2, 3)).toHaveLength(MOST_AT_ONCE)
  })
})
