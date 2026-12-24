/** Goal: a search lists first the lands making a colour your lands lack, the colours your hand asks for before the others, then the cards castable soonest, then the other lands and last a card the view does not hold; cards of one rank keep their order and no card is lost. */
import { describe, expect, it } from 'vitest'
import type { ManaCost, ObjectId, ObjectView } from '@/protocol/generated'
import { fixtureOf } from '@/test-utils/combatTable'
import { likelyFirst } from './searchOrder'

const base = fixtureOf(2).view.objects[0]!
const object = (id: ObjectId, over: Partial<ObjectView>): ObjectView => ({ ...base, id, ...over })
const land = (id: ObjectId, ...subtypes: string[]): ObjectView =>
  object(id, { types: ['Land'], subtypes, colors: [], mana_cost: null })
const spell = (id: ObjectId, value: number, color: ObjectView['colors'][number] = 'Green'): ObjectView =>
  object(id, {
    types: ['Creature'],
    subtypes: [],
    colors: [color],
    mana_cost: [{ Generic: value }] as ManaCost,
  })

const forests = (count: number): ObjectView[] =>
  Array.from({ length: count }, (_, i) => land(100 + i, 'Forest'))
const deck: ObjectView[] = [
  land(1, 'Forest'),
  land(2, 'Swamp'),
  land(3, 'Island'),
  land(4),
  spell(5, 6),
  spell(6, 2),
  spell(7, 4),
  land(8, 'Forest'),
  land(9, 'Forest', 'Island'),
]
const views = new Map(deck.map((card) => [card.id, card] as const))

describe('likelyFirst', () => {
  it.each([
    ['green lands and a blue hand', forests(3), [spell(200, 1, 'Blue')], [3, 9, 2, 6, 7, 5, 1, 4, 8]],
    ['green lands and a black hand', forests(3), [spell(200, 1, 'Black')], [2, 3, 9, 6, 7, 5, 1, 4, 8]],
    ['green lands and an empty hand', forests(1), [], [2, 3, 9, 6, 7, 5, 1, 4, 8]],
    ['no land yet', [], [spell(200, 1, 'Green')], [1, 8, 9, 2, 3, 6, 7, 5, 4]],
    [
      'every colour of the deck in play',
      [...forests(4), land(110, 'Swamp', 'Island')],
      [],
      [5, 6, 7, 1, 2, 3, 4, 8, 9],
    ],
  ] as const)('with %s', (_what, lands, hand, expected) => {
    const ids = deck.map((card) => card.id)
    expect(likelyFirst(ids, views, { lands, hand })).toEqual(expected)
  })

  it('lists a card the view does not hold last and loses none', () => {
    const ids = [77, ...deck.map((card) => card.id)]
    const listed = likelyFirst(ids, views, { lands: [], hand: [] })
    expect(listed.at(-1)).toBe(77)
    expect(listed.toSorted((a, b) => a - b)).toEqual(ids.toSorted((a, b) => a - b))
  })
})
