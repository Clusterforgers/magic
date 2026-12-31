/** Goal: cards a player can not tell apart stand together at the place of the first, whatever their order; any difference that matters (tapped, summoning sick, damage, a counter, an attachment, the zone, the controller, a printing the owner picked, a word of this choice, a hidden card) keeps a card apart and the difference is said; and a press takes the next open card of a group, or puts one back when none is open. */
import { describe, expect, it } from 'vitest'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf } from '@/test-utils/combatTable'
import { apartWords, equalCards, equalNames, pressedOf, zoneWords } from './equalCards'

const fixture = fixtureOf(2)
const model = must(fixture.view.objects.find((object) => object.id === creaturesOf(fixture, 0)[0]))
const plain: ObjectView = {
  ...model,
  attachments: [],
  counters: [],
  permanent: { ...must(model.permanent), tapped: false, damage: 0, summoning_sick: false },
}
const host = must(plain.permanent)

/** The cards 1 to n: equal ones, with `changes` made to some. */
function views(count: number, changes: Record<ObjectId, Partial<ObjectView>> = {}) {
  return new Map<ObjectId, ObjectView | undefined>(
    Array.from({ length: count }, (_, at) => [at + 1, { ...plain, ...changes[at + 1], id: at + 1 }]),
  )
}

const groupsOf = (objects: ReturnType<typeof views>, badges?: ReadonlyMap<ObjectId, string>) =>
  equalCards([...objects.keys()], objects, badges).map(({ ids }) => ids)

describe('equalCards', () => {
  it('puts equal cards together', () => {
    expect(groupsOf(views(4))).toEqual([[1, 2, 3, 4]])
  })

  it.each<[string, Partial<ObjectView>, string | undefined]>([
    ['a tapped one', { permanent: { ...host, tapped: true } }, 'tapped'],
    ['a summoning sick one', { permanent: { ...host, summoning_sick: true } }, 'summoning sick'],
    ['a damaged one', { permanent: { ...host, damage: 1 } }, '1 damage'],
    ['one with a counter', { counters: [['+1/+1', 2]] }, '2 +1/+1 counters'],
    ['one that wears another', { attachments: [1] }, `with ${plain.name}`],
    ['one that exiled a card', { exiled_with: [1] }, `exiled ${plain.name}`],
    ['another printing', { identity: { oracle_id: 'o', printing_id: 'p' } }, 'another printing'],
    ['one in another zone', { zone: { Graveyard: 0 } }, undefined],
    ['one of another player', { controller: 1 }, undefined],
  ])('keeps %s apart and says why', (_, change, words) => {
    const objects = views(3, { 2: change })
    expect(groupsOf(objects)).toEqual([[1, 3], [2]])
    expect(apartWords(equalCards([1, 2, 3], objects), objects).get(2)).toBe(words)
  })

  it('does not part lands by summoning sickness', () => {
    const land: Partial<ObjectView> = { types: ['Land'], permanent: { ...host, summoning_sick: true } }
    expect(groupsOf(views(2, { 1: { types: ['Land'] }, 2: land }))).toEqual([[1, 2]])
  })

  it('keeps a hidden card and a marked one alone', () => {
    const objects = views(4)
    objects.set(2, undefined)
    objects.set(3, undefined)
    expect(groupsOf(objects, new Map([[4, 'Targeted']]))).toEqual([[1], [2], [3], [4]])
  })

  it('numbers only names with several groups', () => {
    const objects = views(3, { 2: { permanent: { ...host, tapped: true } } })
    const names = equalNames(equalCards([1, 2, 3], objects), () => 'Bear')
    expect([...names]).toEqual([
      [1, 'Bear 1'],
      [3, 'Bear 1'],
      [2, 'Bear 2'],
    ])
    expect([...equalNames(equalCards([1, 3], objects), () => 'Bear').values()]).toEqual(['Bear', 'Bear'])
  })
})

describe('a press on a group', () => {
  const group = { head: 1, ids: [1, 2, 3] }
  const all = (): boolean => true
  it.each<[string, ObjectId[], (id: ObjectId) => boolean, boolean, ObjectId | undefined]>([
    ['takes the first', [], all, false, 1],
    ['takes the next', [1], all, false, 2],
    ['takes back the last when all are taken', [1, 2, 3], all, false, 3],
    ['takes back when the choice is full', [1, 2], () => false, false, 2],
    ['takes back the only one of a choice of one', [2], all, true, 2],
    ['does nothing while it is closed', [], () => false, false, undefined],
    ['skips a card that is shut', [1], (id) => id === 3, false, 3],
  ])('%s', (_, chosen, open, single, expected) => {
    expect(pressedOf(group, chosen, open, single)).toBe(expected)
  })
})

describe('zoneWords', () => {
  const lie = (...zones: ObjectView['zone'][]) => {
    const objects = views(zones.length, Object.fromEntries(zones.map((zone, at) => [at + 1, { zone }])))
    return [...objects.keys()].map((id) => zoneWords([...objects.keys()], objects).get(id))
  }

  it.each<[string, ObjectView['zone'][], (string | undefined)[]]>([
    ['one zone', [{ Library: 0 }, { Library: 0 }], [undefined, undefined]],
    ['a library and a graveyard', [{ Graveyard: 0 }, { Library: 0 }], ['graveyard', undefined]],
    ['a hand and a graveyard', [{ Hand: 0 }, { Graveyard: 0 }], [undefined, 'graveyard']],
    [
      'the table, a graveyard and exile',
      ['Battlefield', { Graveyard: 0 }, 'Exile'],
      [undefined, 'graveyard', 'exile'],
    ],
    ['the graveyards of two players', [{ Graveyard: 0 }, { Graveyard: 1 }], [undefined, undefined]],
  ])('says for %s where the cards lie that are not in the first', (_, zones, words) => {
    expect(lie(...zones)).toEqual(words)
  })
})
