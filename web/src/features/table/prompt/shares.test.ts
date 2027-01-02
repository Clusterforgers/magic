/** Goal: for any order of presses, the shares of a division never pass the total, keep one for each target still to be chosen, and can be sent exactly when enough targets hold all of it; a press on a new target joins it, on a chosen one gives it one more and, once nothing is left, takes it back; what is left can be given at once, what destroys a creature first; and the words say "dies" from the lethal share on. */
import { describe, expect, it } from 'vitest'
import type { Target } from '@/protocol/generated'
import {
  givenOf,
  joins,
  lethalFor,
  pressedShare,
  restGiven,
  restWords,
  sharedNoun,
  shareOf,
  sharesFit,
  sharesSentence,
  shareTip,
  shareWords,
  spareOf,
  withShare,
} from './shares'
import type { ShareRule, Shares } from './shares'

const [A, B, C]: [Target, Target, Target] = [
  { Object: { id: 1, counter: 0 } },
  { Object: { id: 2, counter: 0 } },
  { Player: 1 },
]
const rule = (total: number, min = 1, max = 3): ShareRule => ({ total, min, max })
const press = (targets: readonly Target[], by: ShareRule): Shares =>
  targets.reduce<Shares>((shares, target) => pressedShare(shares, target, by), [])
const amounts = (shares: Shares): number[] => shares.map(([, share]) => share)

describe('an amount given out in part ("distribute up to that many")', () => {
  const upTo = (total: number, min = 1, max = 3): ShareRule => ({ ...rule(total, min, max), upTo: true })
  it.each<[string, Target[], ShareRule, boolean]>([
    ['part of it', [A], upTo(3), true],
    ['all of it', [A, B, B], upTo(3), true],
    ['too few targets', [A], upTo(3, 2), false],
    ['part of an amount that is given whole', [A], rule(3), false],
  ])('%s', (_, targets, by, fit) => {
    expect(sharesFit(press(targets, by), by)).toBe(fit)
  })

  it('says so', () => {
    const say = (shares: Shares): string =>
      sharesSentence('Lathiel', 'other creatures', '+1/+1 counters', shares, upTo(3))
    expect(say([])).toBe('Lathiel: Divide up to 3 +1/+1 counters among other creatures. Each press gives 1.')
    expect(say([[A, 1]])).toBe(
      'Lathiel: 2 of 3 +1/+1 counters left. Press a target again to give it more, or Confirm.',
    )
    expect(
      sharedNoun({ total: 3, up_to: true, text: 'Divide up to 3 +1/+1 counters among the targets.' }),
    ).toBe('+1/+1 counters')
  })
})

describe('pressing targets', () => {
  it.each<[string, Target[], ShareRule, number[]]>([
    ['a first press takes one', [A], rule(3), [1]],
    ['more presses give more', [A, A, B], rule(3), [2, 1]],
    ['nothing left: a press takes the target back', [A, A, B, A], rule(3), [1]],
    ['nothing left: another target does not join', [A, A, A, B], rule(3), [3]],
    ['no room: another target does not join', [A, B, C], rule(5, 1, 2), [1, 1]],
    ['one is kept for a target still to be chosen', [A, A], rule(2, 2, 2), []],
    ['two targets of at least two', [A, B], rule(2, 2, 2), [1, 1]],
  ])('%s', (_, targets, by, expected) => {
    expect(amounts(press(targets, by))).toEqual(expected)
  })

  it('never passes the total and never strands a target, for every short run of presses', () => {
    const targets = [A, B, C]
    for (const total of [1, 2, 3, 5]) {
      for (const min of [0, 1, 2, 3].filter((least) => least <= total)) {
        const by = rule(total, min)
        for (let run = 0; run < 3 ** 6; run += 1) {
          const presses = Array.from({ length: 6 }, (_, at) => targets[Math.floor(run / 3 ** at) % 3] ?? A)
          const shares = press(presses, by)
          expect(givenOf(shares)).toBeLessThanOrEqual(total - Math.max(0, min - shares.length))
          expect(amounts(shares).every((share) => share >= 1)).toBe(true)
          if (shares.length >= Math.max(1, min)) expect(sharesFit(restGiven(shares, by), by)).toBe(true)
        }
      }
    }
  })
})

describe('numbers', () => {
  it.each<[number, number[]]>([
    [0, [2]],
    [1, [1, 2]],
    [2, [2, 2]],
    [99, [3, 2]],
    [Number.NaN, [1, 2]],
  ])('a share set to %d comes to %j', (wanted, expected) => {
    const shares: Shares = [
      [A, 1],
      [B, 2],
    ]
    expect(amounts(withShare(shares, A, wanted, rule(5)))).toEqual(expected)
  })

  it.each<[Shares, ShareRule, boolean]>([
    [[], rule(3, 0), true],
    [[], rule(3, 1), false],
    [[[A, 2]], rule(3), false],
    [[[A, 3]], rule(3), true],
    [[[A, 3]], rule(3, 2), false],
  ])('%j under %j can be sent: %s', (shares, by, expected) => {
    expect(sharesFit(shares, by)).toBe(expected)
  })

  it('gives the rest to the lowest shares first', () => {
    const shares: Shares = [
      [A, 1],
      [B, 3],
    ]
    expect(amounts(restGiven(shares, rule(8)))).toEqual([4, 4])
    expect(restGiven([], rule(3))).toEqual([])
  })

  it.each<[string, Shares, number, number[]]>([
    [
      'the cheapest kills first',
      [
        [A, 1],
        [B, 1],
      ],
      4,
      [1, 3],
    ],
    [
      'a kill it cannot reach left aside',
      [
        [A, 1],
        [B, 1],
      ],
      3,
      [1, 2],
    ],
    [
      'a player before a creature that dies already',
      [
        [A, 1],
        [C, 1],
      ],
      4,
      [1, 3],
    ],
    [
      'evenly once every one dies',
      [
        [A, 1],
        [B, 3],
      ],
      6,
      [3, 3],
    ],
  ])('gives the rest to %s', (_words, shares, total, given) => {
    // One damage destroys A, three destroy B, and C is a player.
    const lethal = (target: Target) => (target === A ? 1 : target === B ? 3 : undefined)
    expect(amounts(restGiven(shares, rule(total), lethal))).toEqual(given)
  })

  it.each<[Shares, number, string]>([
    [[[A, 1]], 4, 'Give all 4'],
    [
      [
        [A, 1],
        [B, 1],
      ],
      4,
      'Destroy both',
    ],
    [
      [
        [A, 1],
        [B, 1],
      ],
      3,
      'Split the rest',
    ],
    [
      [
        [A, 1],
        [C, 1],
      ],
      4,
      'Split the rest',
    ],
  ])('names what giving the rest of %j does (%i in all)', (shares, total, words) => {
    const lethal = (target: Target) => (target === A ? 1 : target === B ? 3 : undefined)
    expect(restWords(shares, restGiven(shares, rule(total), lethal), total, lethal)).toBe(words)
  })

  it('knows what is spare and who may join', () => {
    const shares: Shares = [[A, 2]]
    expect(shareOf(shares, A)).toBe(2)
    expect(shareOf(shares, B)).toBe(0)
    expect(spareOf(shares, rule(4, 2))).toBe(1)
    expect(joins(shares, rule(2))).toBe(false)
    expect(joins(shares, rule(4, 1, 1))).toBe(false)
  })
})

describe('words', () => {
  const divide = { total: 3, text: 'Divide 3 damage among the targets.', lethal: [2, null] }

  it('says "dies" from the lethal share on', () => {
    expect(lethalFor(divide, [A, C], A)).toBe(2)
    expect(lethalFor(divide, [A, C], C)).toBeUndefined()
    expect([1, 2, 3].map((share) => shareWords(share, 2))).toEqual(['1', '2 · dies', '3 · dies'])
    expect(shareWords(3, undefined)).toBe('3')
  })

  it('names what is divided', () => {
    expect(sharedNoun(divide)).toBe('damage')
    expect(sharedNoun({ total: 4, text: 'Divide 4 counters among the targets.' })).toBe('counters')
    expect(sharedNoun({ total: 4, text: 'Divide 4 +1/+1 counters among the targets.' })).toBe(
      '+1/+1 counters',
    )
    expect(shareTip('damage', 2, 0, 3)).toBe('Press to give it 1 damage · 2 destroys it')
    expect(shareTip('damage', 2, 1, 2)).toBe('Press to give it 1 more · 2 destroys it')
    expect(shareTip('damage', 2, 2, 1)).toBe('Press to give it 1 more')
    expect(shareTip('damage', 2, 1, 0)).toBe('Press to take it back')
    expect(shareTip('counters', undefined, 0, 1)).toBe('Press to give it 1 counter')
    expect(shareTip('+1/+1 counters', undefined, 0, 1)).toBe('Press to give it 1 +1/+1 counter')
  })

  it.each<[Shares, ShareRule, string]>([
    [[], rule(3), 'Bolt: Divide 3 damage among one or two targets. Each press gives 1.'],
    [[[A, 1]], rule(3), 'Bolt: 2 of 3 damage left. Press a target again to give it more.'],
    [[[A, 1]], rule(3, 2), 'Bolt: 2 of 3 damage left. Choose 1 more target.'],
    [[[A, 3]], rule(3), 'Bolt: All 3 damage given out. Confirm, or press a target to take it back.'],
  ])('after %j says what is left', (shares, by, expected) => {
    expect(sharesSentence('Bolt', 'one or two targets', 'damage', shares, by)).toBe(expected)
  })
})
