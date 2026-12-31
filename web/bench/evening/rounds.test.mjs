// Goal: the time an object stands on the stack runs from the last change of the stack to the moment it leaves, one entry for each that leaves, told apart by whether the player was asked meanwhile; what arrives, other messages and a stack that stays as it is add nothing.
import { describe, expect, it } from 'vitest'
import { rounds } from './rounds.mjs'

const stack = (t, count) => ({ t, message: { type: 'Events', table: { stack: { count } } } })
const ask = (t, kind) => ({ t, message: { type: 'Decision', decision: { kind: { [kind]: {} } } } })

describe('rounds', () => {
  it.each([
    ['nothing on the stack', [stack(0, 0), stack(900, 0)], []],
    ['a spell that resolves', [stack(100, 1), stack(1600, 0)], [[1.5, false]]],
    ['passes in between', [stack(100, 1), stack(700, 1), stack(1600, 0)], [[1.5, false]]],
    ['a question at priority', [stack(100, 1), ask(300, 'Priority'), stack(2100, 0)], [[2, true]]],
    ['another question', [stack(100, 1), ask(300, 'PayMana'), stack(2100, 0)], [[2, false]]],
    ['a question before the spell', [ask(0, 'Priority'), stack(100, 1), stack(1100, 0)], [[1, false]]],
    [
      'two in turn',
      [stack(0, 1), stack(500, 2), stack(1500, 1), stack(4500, 0)],
      [
        [1, false],
        [3, false],
      ],
    ],
    ['a spell that stays', [stack(100, 1), stack(900, 1)], []],
  ])('%s', (_, frames, expected) => {
    expect(rounds(frames).map((one) => [one.seconds, one.asked])).toEqual(expected)
  })
})
