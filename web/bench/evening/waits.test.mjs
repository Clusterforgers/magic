// Goal: a wait is the time between two batches, or from the player's answer to the next batch, while no question of theirs stands; its cause is what the others decided and, for passes, whether the stack was empty, held something, or held one more of what just resolved.
import { describe, expect, it } from 'vitest'
import { byCause, waits } from './waits.mjs'

const spell = (id, name) => ({ id, name, zone: 'Stack' })
const batch = (t, events, { objects = [], gone = [], step = 'Main1' } = {}) => ({
  t,
  way: 'in',
  message: {
    type: 'Events',
    events: events.map((name) => ({ Public: { [name]: {} } })),
    table: { turn: { number: 1, step } },
    objects,
    gone,
  },
})
const deciding = (kind) => ({ t: 0, way: 'in', message: { type: 'Deciding', seats: [{ seat: 1, kind }] } })
const ask = (t) => ({ t, way: 'in', message: { type: 'Decision' } })
const answer = (t) => ({ t, way: 'out', message: { type: 'Answer' } })

describe('waits', () => {
  it.each([
    ['the first batch', [batch(0, ['StepBegan'])], []],
    [
      'a play of another seat',
      [batch(0, ['StepBegan']), deciding('Priority'), batch(800, ['SpellCast'])],
      [[0.8, 'others: a play']],
    ],
    [
      'another question of theirs',
      [batch(0, ['SpellCast']), deciding('PayMana'), batch(800, ['ManaSpent'])],
      [[0.8, 'others: PayMana']],
    ],
    [
      'passes with an empty stack',
      [batch(0, ['StepBegan'], { step: 'End' }), deciding('Priority'), batch(500, ['PriorityPassed'])],
      [[0.5, 'passes: End']],
    ],
    [
      'the time a question of the player stands',
      [batch(0, ['StepBegan']), deciding('Priority'), ask(10), answer(4000), batch(4300, ['PriorityPassed'])],
      [[0.3, 'passes: Main1']],
    ],
    [
      'a batch under a question',
      [batch(0, ['StepBegan']), deciding('Priority'), ask(10), batch(4300, ['PriorityPassed'])],
      [],
    ],
    [
      'three like triggers and another',
      [
        batch(0, ['AbilityTriggered'], {
          objects: [spell(1, 'Other'), spell(2, 'Like'), spell(3, 'Like'), spell(4, 'Like')],
        }),
        deciding('Priority'),
        batch(500, ['PriorityPassed'], { gone: [4] }),
        batch(1000, ['PriorityPassed'], { gone: [3] }),
        batch(1500, ['PriorityPassed'], { gone: [2] }),
        batch(2000, ['PriorityPassed'], { gone: [1] }),
      ],
      [
        [0.5, 'passes: over the stack'],
        [0.5, 'passes: over one more of the same'],
        [0.5, 'passes: over one more of the same'],
        [0.5, 'passes: over the stack'],
      ],
    ],
  ])('%s', (_, frames, expected) => {
    expect(waits(frames).map((one) => [one.seconds, one.cause])).toEqual(expected)
  })

  it('adds up what a cause costs in a hundred turns', () => {
    const found = [
      { seconds: 2, cause: 'a' },
      { seconds: 1, cause: 'b' },
      { seconds: 2, cause: 'a' },
    ]
    const rows = byCause([{ turns: 10, found }])
    expect(rows.map((row) => [row.cause, row.count.mean, row.seconds.mean])).toEqual([
      ['all', 30, 50],
      ['a', 20, 40],
      ['b', 10, 10],
    ])
  })
})
