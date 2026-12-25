// Goal: the options of a long list that the viewer's own cards have stand first, the most frequent before the others, whatever the cards of other seats and of the asking card have.
import { describe, expect, it } from 'vitest'
import type { ObjectView } from '@/protocol/generated'
import { card } from '@/test-utils/cards'
import { ownFirst } from './ownFirst'

const TYPES = ['Advisor', 'Druid', 'Elf', 'Golem', 'Time Lord', 'Wizard']
const of = (id: number, subtypes: string[], owner = 0): ObjectView => card({ id, subtypes, owner })
const ELF = ['Elf', 'Druid']

describe('the options of the own cards', () => {
  it.each<[string, ObjectView[], string[]]>([
    ['no cards', [], []],
    ['one card with two types', [of(1, ELF)], ['Druid', 'Elf']],
    ['the most frequent type', [of(1, ELF), of(2, ['Elf', 'Wizard'])], ['Elf', 'Druid', 'Wizard']],
    ['a type of two words', [of(1, ['Time Lord'])], ['Time Lord']],
    ['the cards of another seat', [of(1, ELF, 1)], []],
    ['the card that asks', [of(9, ['Golem'])], []],
    ['a card without one of them', [of(1, ['Forest'])], []],
  ])('%s', (_what, objects, first) => {
    expect(ownFirst(TYPES, objects, 0, 9).map((place) => TYPES[place])).toEqual(first)
  })

  it('are at most the ten with a number key', () => {
    const many = Array.from({ length: 14 }, (_, n) => `Type${String.fromCharCode(65 + n)}`)
    expect(ownFirst(many, [of(1, many)], 0, 9)).toHaveLength(10)
  })
})
