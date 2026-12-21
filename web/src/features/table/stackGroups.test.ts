// Goal: a crowded stack folds runs of the same ability of one source (and copies of one spell) into groups with their members top first and a key that survives the top ones resolving, never folds spells, other controllers, other texts, triggers on other things or items apart, the strip keeps as many chips as fit its width, the top one always, all of them only where they fit without the "+N more" button and otherwise those that fit beside it, and two counts that alternate settle on the smaller; a ghost draws over the chip of the group it stood before, a ghost whose place has gone stands in the row.
import { describe, expect, it } from 'vitest'
import type { ObjectView } from '@/protocol/generated'
import type { Ghost } from './fx/model'
import { chipsThatFit, groupStack, placeGhosts, settledFit } from './stackGroups'

const item = (id: number, extra: Partial<ObjectView> = {}): ObjectView => ({
  id,
  owner: 0,
  controller: 0,
  zone: 'Stack',
  name: 'Soul Warden',
  mana_cost: null,
  supertypes: [],
  types: [],
  subtypes: [],
  colors: [],
  power: null,
  toughness: null,
  abilities: [],
  permanent: null,
  kind: 'Ability',
  source: 100,
  rules_text: 'You gain 1 life.',
  ...extra,
})

const spell = (id: number, name = 'Lightning Bolt'): ObjectView =>
  item(id, { kind: 'Card', name, source: undefined, rules_text: undefined })

const byId = (objects: ObjectView[]): Record<number, ObjectView> =>
  Object.fromEntries(objects.map((object) => [object.id, object]))

const copy = (id: number): ObjectView =>
  item(id, {
    kind: 'Card',
    name: 'Lightning Bolt',
    source: undefined,
    rules_text: undefined,
    copy: { of: 1 },
  })

describe('groupStack', () => {
  it.each<[string, ObjectView[], number[], number[][]]>([
    [
      'six triggers of one source',
      [1, 2, 3, 4, 5, 6].map((id) => item(id)),
      [1, 2, 3, 4, 5, 6],
      [[1, 2, 3, 4, 5, 6]],
    ],
    ['two spells of the same name', [spell(1), spell(2)], [1, 2], [[1], [2]]],
    ['copies of one spell', [spell(1), copy(2), copy(3)], [1, 2, 3], [[1], [2, 3]]],
    ['the same text of two sources', [item(1), item(2, { source: 101 })], [1, 2], [[1], [2]]],
    ['two texts of one source', [item(1), item(2, { rules_text: 'Draw a card.' })], [1, 2], [[1], [2]]],
    ['two controllers', [item(1), item(2, { controller: 1 })], [1, 2], [[1], [2]]],
    ['a run broken by a spell', [item(1), item(2), spell(3), item(4)], [1, 2, 3, 4], [[1, 2], [3], [4]]],
    ['an object not in the view', [item(1)], [1, 9], [[1], [9]]],
    [
      'copies that triggered on other dice',
      [item(1, { trigger: { players: [0], amount: 5 } }), item(2, { trigger: { players: [0], amount: 4 } })],
      [1, 2],
      [[1], [2]],
    ],
    [
      'copies that triggered on the same thing',
      [item(1, { trigger: { objects: ['Bear'] } }), item(2, { trigger: { objects: ['Bear'] } })],
      [1, 2],
      [[1, 2]],
    ],
  ])('%s', (_case, objects, ids, expected) => {
    expect(groupStack(ids, byId(objects)).map((group) => group.ids)).toEqual(expected)
  })

  it('keys a group by its bottom member, so the key stays as the top ones resolve', () => {
    const objects = [1, 2, 3].map((id) => item(id))
    const before = groupStack([1, 2, 3], byId(objects))
    const after = groupStack([2, 3], byId(objects))
    expect(before[0]?.key).toBe(after[0]?.key)
  })
})

describe('chipsThatFit', () => {
  it.each<[string, number[], number, number]>([
    ['all fit', [80, 170, 260], 300, 3],
    ['the last one runs over', [80, 170, 260], 200, 2],
    ['an edge on the line fits', [80, 170], 170, 2],
    ['even the top one is too wide', [400, 500], 300, 1],
    ['nothing laid out', [0, 0, 0], 0, 3],
    ['no chips', [], 300, 0],
    // A column beside a prompt's cards: 40 px chips 6 px apart under 4 px of padding, ends being their bottoms.
    ['three chips in a column beside 139 px cards', [44, 90, 136], 151, 3],
    ['two in a column beside 105 px cards', [44, 90, 136], 117, 2],
  ])('%s', (_case, rights, width, expected) => {
    expect(chipsThatFit(rights, width)).toBe(expected)
  })

  it.each<[string, number[], number, number, number]>([
    ['all fit without the button', [80, 170, 260], 300, 80, 3],
    ['all fit only where the button would stand', [80, 170, 260], 260, 80, 3],
    ['the ones beside the button', [80, 170, 260, 350], 300, 80, 2],
    ['the top one beside a wide button', [80, 170, 260], 200, 150, 1],
  ])('with the button: %s', (_case, rights, width, button, expected) => {
    expect(chipsThatFit(rights, width, button)).toBe(expected)
  })
})

describe('settledFit', () => {
  it.each<[string, number[], number]>([
    ['takes a new count', [3, 2], 2],
    ['keeps a count that measures itself', [2, 2], 2],
    ['takes counts that only grow', [1, 2, 3], 3],
    ['settles two counts that alternate on the smaller', [3, 2, 3], 2],
    ['settles a longer cycle on the smaller of the last two', [3, 1, 2, 3], 2],
  ])('%s', (_case, [first = 0, ...measures], settled) => {
    const tried = new Set<number>()
    let drawn = first
    for (const measured of measures) drawn = settledFit(drawn, measured, tried)
    expect(drawn).toBe(settled)
  })
})

describe('placeGhosts', () => {
  const ghost = (token: number, before: number | null): Ghost => ({
    token,
    hold: 0,
    object: item(900 + token),
    before,
    damage: 0,
  })
  const groups = groupStack([1, 2, 3, 4], byId([item(1), item(2), spell(3), item(4, { source: 101 })]))

  it.each<[string, Ghost[], Record<number, number[]>, number[]]>([
    ['draws nothing without ghosts', [], {}, []],
    ['draws a ghost over the chip it stood before', [ghost(1, 3)], { 3: [1] }, []],
    ['draws a ghost before a folded member over its group', [ghost(1, 2)], { 1: [1] }, []],
    ['keeps the ghosts of one chip in the order they came', [ghost(2, 1), ghost(1, 1)], { 1: [2, 1] }, []],
    ['stands a ghost that stood last in the row', [ghost(1, null)], {}, [1]],
    ['stands a ghost whose item has gone too in the row', [ghost(1, 7), ghost(2, 4)], { 4: [2] }, [1]],
  ])('%s', (_case, ghosts, over, rest) => {
    const placed = placeGhosts(groups, ghosts)
    const tokens = Object.fromEntries([...placed.over].map(([id, all]) => [id, all.map((one) => one.token)]))
    expect(tokens).toEqual(over)
    expect(placed.rest.map((one) => one.token)).toEqual(rest)
  })
})
