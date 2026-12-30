// Goal: a question that lists the cards of a merged permanent names each by its own print, wherever the card whose id the permanent keeps stands in the pile, and one about the permanent alone names the permanent.
import { describe, expect, it } from 'vitest'
import type { ObjectView } from '@/protocol/generated'
import { withMergedParts } from './mergedParts'

const view = (id: number, name: string, merged?: [number, string][]): ObjectView => ({
  id,
  name,
  owner: 0,
  controller: 0,
  zone: 'Battlefield',
  mana_cost: null,
  supertypes: [],
  types: ['Creature'],
  subtypes: [],
  colors: [],
  power: 4,
  toughness: 4,
  abilities: [],
  permanent: null,
  merged: merged?.map(([part, called]) => ({ id: part, name: called, identity: { oracle_id: `o${part}` } })),
})
const PILE = view(3, 'Gemrazer', [
  [7, 'Gemrazer'],
  [3, 'Grizzly Bears'],
  [8, 'Porcuparrot'],
])

describe('withMergedParts', () => {
  it.each<[string, number[], (ObjectView | undefined)[], (string | undefined)[]]>([
    ['the whole pile', [3, 7, 8], [PILE, undefined, undefined], ['Grizzly Bears', 'Gemrazer', 'Porcuparrot']],
    [
      'in another order',
      [8, 3, 7],
      [undefined, PILE, undefined],
      ['Porcuparrot', 'Grizzly Bears', 'Gemrazer'],
    ],
    [
      'with other cards',
      [3, 5, 8],
      [PILE, view(5, 'Forest'), undefined],
      ['Grizzly Bears', 'Forest', 'Porcuparrot'],
    ],
    ['the permanent alone', [3, 5], [PILE, view(5, 'Forest')], ['Gemrazer', 'Forest']],
    ['no merge', [5, 6], [view(5, 'Forest'), undefined], ['Forest', undefined]],
  ])('names %s', (_, cards, known, names) => {
    expect(withMergedParts(cards, known).map((card) => card?.name)).toEqual(names)
  })

  it('draws the print of each part, not the size of the pile', () => {
    const [bears] = withMergedParts([3, 7, 8], [PILE, undefined, undefined])
    expect(bears).toMatchObject({ id: 3, identity: { oracle_id: 'o3' }, power: null })
    expect(bears?.merged).toBeUndefined()
  })
})
