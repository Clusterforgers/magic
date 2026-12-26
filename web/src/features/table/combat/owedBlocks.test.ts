// Goal: a creature that must block several attackers is declared at each of them it can block, and no block is added for any other creature.
import { describe, expect, it } from 'vitest'

import type { BlockOptions } from '@/protocol/generated'

import { withOwedBlocks } from './owedBlocks'

const [GUARD, BEAR, WOLF, FOX, OX] = [1, 2, 10, 11, 12]

const options = (over: Partial<BlockOptions>): BlockOptions => ({
  blockers: [
    { object: GUARD, can_block: [WOLF, FOX, OX], extra: 2 },
    { object: BEAR, can_block: [WOLF, FOX, OX] },
  ],
  ...over,
})

describe('withOwedBlocks', () => {
  it.each([
    ['nothing is required', {}, [[GUARD, WOLF]], [[GUARD, WOLF]]],
    ['one block is required', { required: [GUARD] }, [[GUARD, FOX]], [[GUARD, FOX]]],
    [
      'three are required',
      { required: [GUARD, GUARD, GUARD] },
      [[GUARD, FOX]],
      [
        [GUARD, FOX],
        [GUARD, WOLF],
        [GUARD, OX],
      ],
    ],
    ['the creature blocks nothing yet', { required: [GUARD, GUARD] }, [[BEAR, FOX]], [[BEAR, FOX]]],
    [
      'an attacker is full',
      { required: [GUARD, GUARD, GUARD], max_blockers: [[OX, 1]] },
      [
        [BEAR, OX],
        [GUARD, WOLF],
      ],
      [
        [BEAR, OX],
        [GUARD, WOLF],
        [GUARD, FOX],
      ],
    ],
    [
      'an attacker needs two blockers and has none',
      { required: [GUARD, GUARD, GUARD], min_blockers: [[OX, 2]] },
      [[GUARD, WOLF]],
      [
        [GUARD, WOLF],
        [GUARD, FOX],
      ],
    ],
    [
      'a named attacker is owed beside another',
      {
        required: [GUARD],
        blockers: [{ object: GUARD, can_block: [WOLF, FOX, OX], extra: 1, named: [FOX] }],
      },
      [[GUARD, WOLF]],
      [
        [GUARD, WOLF],
        [GUARD, FOX],
      ],
    ],
    [
      'the named attacker is blocked already',
      {
        required: [GUARD],
        blockers: [{ object: GUARD, can_block: [WOLF, FOX, OX], extra: 1, named: [FOX] }],
      },
      [[GUARD, FOX]],
      [[GUARD, FOX]],
    ],
  ] as [string, Partial<BlockOptions>, [number, number][], [number, number][]][])(
    '%s',
    (_, over, chosen, expected) => {
      expect(withOwedBlocks(options(over), chosen)).toEqual(expected)
    },
  )
})
