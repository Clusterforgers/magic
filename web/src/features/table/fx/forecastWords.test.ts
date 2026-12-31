/** Goal: every kind of stack-forecast change reads in the fewest words ("+3/+3 → 7/7", "3 damage · will die", "−3 → 37"), signs carry a true minus, a counter that the new power and toughness already say is left out, and a card or seat with no change has no words. */
import { describe, expect, it } from 'vitest'
import type { Change } from '@/protocol/generated'
import { changeWords, forecastWords, signed } from './forecastWords'

describe('one change', () => {
  it.each<[string, Change, string]>([
    ['a pump', { Stats: { power: [4, 7], toughness: [4, 7] } }, '+3/+3 → 7/7'],
    ['a shrink', { Stats: { power: [3, 1], toughness: [3, 1] } }, '−2/−2 → 1/1'],
    ['a power-only change', { Stats: { power: [2, 4], toughness: [2, 2] } }, '+2/+0 → 4/2'],
    ['damage', { Damage: { amount: 3 } }, '3 damage'],
    ['destroyed', { Leaves: { fate: 'Destroyed' } }, 'will be destroyed'],
    ['a death', { Leaves: { fate: 'Dies' } }, 'will die'],
    ['sacrificed', { Leaves: { fate: 'Sacrificed' } }, 'will be sacrificed'],
    ['exiled', { Leaves: { fate: 'Exiled' } }, 'will be exiled'],
    ['a bounce', { Leaves: { fate: 'Hand' } }, 'to hand'],
    ['to the library', { Leaves: { fate: 'Library' } }, 'to library'],
    ['to the graveyard', { Leaves: { fate: 'Graveyard' } }, 'to graveyard'],
    ['countered', { Leaves: { fate: 'Countered' } }, 'will be countered'],
    ['tapped', 'Tapped', 'will be tapped'],
    ['untapped', 'Untapped', 'will untap'],
    ['two counters', { Counters: { kind: '+1/+1', count: [0, 2] } }, '+2 +1/+1 counters'],
    ['one loyalty counter off', { Counters: { kind: 'loyalty', count: [4, 3] } }, '−1 loyalty counter'],
    ['a named counter', { Counters: { kind: { Other: 'lore' }, count: [1, 2] } }, '+1 lore counter'],
    ['life lost', { Life: { life: 40, life_after: 37 } }, '−3 → 37'],
    ['life gained', { Life: { life: 20, life_after: 24 } }, '+4 → 24'],
    ['life to zero', { Life: { life: 3, life_after: 0 } }, '−3 → 0'],
  ])('%s reads "%s"', (_what, change, words) => {
    expect(changeWords(change)).toBe(words)
  })

  it('names the new controller when it can', () => {
    const change: Change = { Control: { controller: 1 } }
    expect(changeWords(change)).toBe('will change control')
    expect(changeWords(change, (seat) => `Seat ${seat + 1}`)).toBe('to Seat 2')
  })
})

describe('a card or seat', () => {
  it.each<[string, Change[], string]>([
    [
      'the counter that is the whole change is said once',
      [{ Stats: { power: [8, 9], toughness: [8, 9] } }, { Counters: { kind: '+1/+1', count: [0, 1] } }],
      '+1/+1 → 9/9',
    ],
    [
      'so are three of them',
      [{ Stats: { power: [2, 5], toughness: [2, 5] } }, { Counters: { kind: '+1/+1', count: [1, 4] } }],
      '+3/+3 → 5/5',
    ],
    [
      'a counter beside another pump is said',
      [{ Stats: { power: [2, 5], toughness: [2, 5] } }, { Counters: { kind: '+1/+1', count: [0, 1] } }],
      '+3/+3 → 5/5 · +1 +1/+1 counter',
    ],
    [
      'a counter of another kind is said',
      [{ Stats: { power: [2, 3], toughness: [2, 3] } }, { Counters: { kind: 'loyalty', count: [0, 1] } }],
      '+1/+1 → 3/3 · +1 loyalty counter',
    ],
    ['a counter alone is said', [{ Counters: { kind: '+1/+1', count: [0, 1] } }], '+1 +1/+1 counter'],
  ])('%s', (_what, changes, words) => {
    expect(forecastWords(changes)).toBe(words)
  })

  it('joins its changes in the engine order', () => {
    expect(forecastWords([{ Damage: { amount: 3 } }, { Leaves: { fate: 'Dies' } }])).toBe(
      '3 damage · will die',
    )
  })

  it('has no words without a change', () => {
    expect(forecastWords([])).toBeNull()
  })

  it.each([
    [3, '+3'],
    [0, '+0'],
    [-4, '−4'],
  ])('signs %i as %s', (delta, words) => {
    expect(signed(delta)).toBe(words)
  })
})
