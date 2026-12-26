/** Goal: equal creatures that may attack alike stand in one pile per place in the attack, and one with a choice, a duty or a price of its own stands alone; one more goes to a defender from home first and then from where the most are, one less stays home; a split gives everyone the same number and the first ones what is left; however the group is shared, no creature is lost or attacks twice. */
import { describe, expect, it } from 'vitest'
import type { AttackerOption, AttackTarget, ObjectId } from '@/protocol/generated'
import { countAt, oneLess, oneMore, pilesOf, shared } from './attackPiles'

const BO: AttackTarget = { Player: 1 }
const CY: AttackTarget = { Player: 2 }
const DI: AttackTarget = { Player: 3 }
const ALL = [BO, CY, DI]
const able = (object: ObjectId, more: Partial<AttackerOption> = {}): AttackerOption => ({
  object,
  defenders: ALL,
  ...more,
})
const ids = (count: number): ObjectId[] => Array.from({ length: count }, (_, index) => index + 10)

describe('piles', () => {
  it('stand by place in the attack', () => {
    const piles = pilesOf(
      [10, 11, 12, 13].map((id) => able(id)),
      [],
      new Map([
        [12, BO],
        [13, CY],
      ]),
    )
    expect(piles.get(10)).toBe(piles.get(11))
    expect(new Set(piles.values()).size).toBe(3)
  })

  it.each<[string, Partial<AttackerOption>]>([
    ['exert', { exert: true }],
    ['enlist', { r114_enlist: [99] }],
  ])('leave out a creature with a choice of its own: %s', (_name, more) => {
    const piles = pilesOf([able(10), able(11, more)], [], new Map())
    expect([...piles.keys()]).toEqual([10])
  })

  it.each<[string, Partial<AttackerOption>]>([
    ['other players', { defenders: [BO] }],
    ['a price in mana', { tax: [[BO, [{ Generic: 2 }]]] }],
    ['a price in life', { life: [[BO, 2]] }],
  ])('keep apart what attacks at %s', (_name, more) => {
    const piles = pilesOf([able(10), able(11, more)], [], new Map())
    expect(piles.get(10)).not.toBe(piles.get(11))
  })

  it('leave out one that must attack, and all of them beside one that may form a band', () => {
    expect([...pilesOf([able(10), able(11)], [11], new Map()).keys()]).toEqual([10])
    expect(pilesOf([able(10), able(11, { banding: true })], [], new Map()).size).toBe(0)
  })
})

describe('sharing', () => {
  it.each([1, 2, 3, 4, 14, 15, 16, 31])('%i creatures split evenly', (count) => {
    const chosen = shared(ids(count), ALL)
    const counts = ALL.map((target) => countAt(ids(count), chosen, target))
    expect(counts.reduce((sum, one) => sum + one)).toBe(count)
    expect(Math.max(...counts) - Math.min(...counts)).toBeLessThan(2)
    expect([...counts].sort((a, b) => b - a)).toEqual(counts)
  })

  it('takes one more from home first, then from the last defender the most others attack', () => {
    const group = ids(6)
    const chosen = shared(group.slice(0, 5), ALL)
    expect(oneMore(group, chosen, BO, ALL)).toBe(group[5])
    chosen.set(group[5] ?? 0, DI)
    expect(chosen.get(oneMore(group, chosen, BO, ALL) ?? 0)).toEqual(DI)
    expect(oneMore([], chosen, BO, ALL)).toBeUndefined()
  })

  it('steps to every share there is', () => {
    const group = ids(15)
    const chosen = shared(group, ALL)
    for (const [target, want] of [
      [BO, 6],
      [CY, 5],
      [DI, 4],
      [BO, 15],
      [CY, 3],
      [DI, 0],
    ] as const) {
      while (countAt(group, chosen, target) < want) {
        const id = oneMore(group, chosen, target, ALL)
        if (id === undefined) throw new Error('nobody left')
        chosen.set(id, target)
      }
      while (countAt(group, chosen, target) > want) chosen.delete(oneLess(group, chosen, target) ?? 0)
      expect(countAt(group, chosen, target)).toBe(want)
      expect(chosen.size).toBeLessThanOrEqual(15)
    }
    expect(oneLess(group, chosen, DI)).toBeUndefined()
  })
})
