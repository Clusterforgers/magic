/** Goal: the number of a seat's mana is told in short plain lines whatever makes it: lands and creatures by their count, tokens as words with a plural, other permanents by name, a bonus with its sign, the pool, and mana for some things alone with what for. */
import { describe, expect, it } from 'vitest'
import type { ManaNowView, ManaPartView } from '@/protocol/generated'
import { kindsOf, manaLines, manaSpoken } from './manaNow'

const now = (total: number, parts: ManaPartView[], kinds: ManaNowView['kinds'] = [0, 0, 0, 0, 0, 0]) => ({
  total,
  kinds,
  parts,
})

describe('manaLines', () => {
  it.each<[string, ManaPartView, string, string]>([
    ['lands', { from: 'Lands', count: 5, mana: 5 }, '5 lands', '5'],
    ['one land', { from: 'Lands', count: 1, mana: 1 }, '1 land', '1'],
    ['creatures', { from: 'Creatures', count: 2, mana: 2 }, '2 creatures', '2'],
    ['a bonus', { from: 'Bonus', name: 'Overflowing Mana', mana: 5 }, 'Overflowing Mana', '+5'],
    ['a rule that takes', { from: 'Bonus', name: 'Damping Sphere', mana: -1 }, 'Damping Sphere', '−1'],
    ['tokens', { from: 'Named', name: 'Treasure', count: 2, mana: 2 }, '2 Treasures', '2'],
    ['one token', { from: 'Named', name: 'Treasure', count: 1, mana: 1 }, '1 Treasure', '1'],
    ['a permanent', { from: 'Named', name: 'Sol Ring', count: 1, mana: 2 }, 'Sol Ring', '2'],
    ['two alike', { from: 'Named', name: 'Ancient Tomb', count: 2, mana: 4 }, 'Ancient Tomb ×2', '4'],
    ['the pool', { from: 'Pool', mana: 3 }, 'In the pool', '3'],
  ])('%s', (_name, part, what, mana) => {
    const [line] = manaLines(now(9, [part]))
    expect(line).toMatchObject({ what, mana })
  })

  it('says what mana for some things alone is for, apart from the total', () => {
    const [line] = manaLines(
      now(0, [
        { from: 'Named', name: 'Workshop', count: 1, mana: 3, only: [{ Spell: { types: ['Artifact'] } }] },
      ]),
    )
    expect(line?.what).toBe('Workshop, only for artifact spells')
    expect(line?.mana).toBe('+3')
  })
})

describe('the kinds and the words', () => {
  it('lists the kinds in the order of a cost, those with none left out', () => {
    expect(kindsOf(now(5, [], [2, 0, 0, 0, 3, 1]))).toEqual([
      { type: 'White', count: 2 },
      { type: 'Green', count: 3 },
      { type: 'Colorless', count: 1 },
    ])
  })

  it('reads the number first, then each part', () => {
    const parts: ManaPartView[] = [
      { from: 'Lands', count: 5, mana: 5 },
      { from: 'Bonus', name: 'Overflowing Mana', mana: 5 },
    ]
    expect(manaSpoken(now(10, parts))).toBe('10 mana now. 5 lands: 5. Overflowing Mana: +5.')
  })
})
