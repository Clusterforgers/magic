/** Goal: every reason the engine gives for a barred option is said in a few words that name what is lacking, the short mana first when there is some; a card nothing of which can be played says it for each way; and the barred options take their places among those that can be chosen, wherever they stand. */
import { describe, expect, it } from 'vitest'
import type { ManaCost, Why } from '@/protocol/generated'
import { barredLine, barredWords, withBarred } from './barredText'

const cost = (...symbols: ManaCost): ManaCost => symbols

describe('barredWords', () => {
  it.each<[string, Why, ManaCost | undefined, string]>([
    ['mana', { Mana: { cost: cost({ Generic: 4 }), at_hand: 2 } }, cost({ Generic: 2 }), 'Needs {2} more'],
    [
      'a color',
      { Mana: { cost: cost({ Colored: 'Blue' }), at_hand: 3 } },
      cost({ Colored: 'Blue' }),
      'Needs {U} more',
    ],
    [
      'mana of no known amount',
      { Mana: { cost: cost({ Generic: 4 }), at_hand: 2 } },
      undefined,
      'Costs {4}: you have 2 mana',
    ],
    ['a part', { Part: { needs: 'Sacrifice an artifact' } }, undefined, 'No artifact to sacrifice'],
    [
      'two of a part',
      { Part: { needs: 'Sacrifice 2 creatures.' } },
      undefined,
      "You can't sacrifice 2 creatures",
    ],
    [
      'a target',
      { Target: { needs: 'a creature', zone: 'Battlefield' } },
      undefined,
      'No target: needs a creature',
    ],
    ['a host', { Host: { needs: 'a creature', by: 'Enchant' } }, undefined, 'Needs a creature to enchant'],
    ['a rule', { ForbiddenBy: { name: 'Grand Abolisher' } }, undefined, 'Grand Abolisher stops it now'],
    ['an unnamed rule', { ForbiddenBy: {} }, undefined, 'An effect stops it now'],
    ['the time', 'SorcerySpeed', undefined, 'Only in your main phase with an empty stack'],
    [
      'its condition',
      { Unmet: { needs: 'you control a commander' } },
      undefined,
      'Only if you control a commander',
    ],
    ['its own words', 'OwnCondition', undefined, 'Its condition is not met'],
  ])('says %s', (_what, why, short, words) => {
    expect(barredWords(why, short)).toBe(words)
  })

  it('puts the way before its reason', () => {
    const why: Why = { Mana: { cost: cost({ Generic: 1 }), at_hand: 0 } }
    const line = barredLine({ at: 0, option: { Label: 'Evoke {1}{B}' }, why, short: cost({ Generic: 1 }) })
    expect(line).toBe('Evoke {1}{B}: needs {1} more.')
  })
})

describe('withBarred', () => {
  it.each<[string, string[], number[], string[]]>([
    ['none barred', ['a', 'b'], [], ['a', 'b']],
    ['the first', ['b'], [0], ['0', 'b']],
    ['the last', ['a'], [1], ['a', '1']],
    ['on both sides', ['b'], [0, 2], ['0', 'b', '2']],
    ['between', ['a', 'c'], [1], ['a', '1', 'c']],
  ])('%s', (_what, usable, places, order) => {
    const all = withBarred(
      usable,
      places.map((at) => ({ at })),
    )
    expect(all.map((entry) => (typeof entry === 'string' ? entry : String(entry.at)))).toEqual(order)
  })
})
