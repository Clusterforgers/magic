// Goal: a phone says whose card a stack item aims at (the viewer's own as "your", at most two targets named, those gone left out), what the top ability does as a whole sentence (a keyword alone with its meaning) and nothing for a spell, and what waits below it by name with its count, for stacks of any size.
import { describe, expect, it } from 'vitest'
import type { ObjectView, Target } from '@/protocol/generated'
import { groupStack } from './stackGroups'
import { ownedTargets } from './stackNote'
import { stackWords } from './stackWords'
import type { StackEntry } from './stackTargets'

const NAMES = ['Ana', 'Bo', 'Silas', 'Di']
const name = (seat: number): string => NAMES[seat] ?? `Seat ${seat}`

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
  rules_text: 'Whenever another creature enters, you gain 1 life.',
  ...extra,
})
const spell = (id: number, called: string): ObjectView =>
  item(id, { kind: 'Card', name: called, source: undefined, rules_text: 'Draw a card.' })
const byId = (objects: readonly ObjectView[]): Record<number, ObjectView> =>
  Object.fromEntries(objects.map((object) => [object.id, object]))

const card = (id: number): Target => ({ Object: { id, counter: 0 } })
const seat = (player: number): Target => ({ Player: player })
const entry = (targets: readonly (readonly [Target, boolean])[]): StackEntry => ({
  id: 1,
  controller: 0,
  targets: targets.map(([target, gone], index) => ({ key: String(index), target, onStack: false, gone })),
})

describe('ownedTargets', () => {
  const table = byId([
    item(10, { name: 'Hill Giant', controller: 1 }),
    item(11, { name: 'Wind Drake', controller: 2 }),
    item(12, { name: 'Serra Angel', controller: 0 }),
    item(13, { name: '', controller: 3 }),
  ])
  it.each<[string, readonly (readonly [Target, boolean])[], number | null, string]>([
    ['nothing', [], 0, ''],
    ['another player', [[seat(1), false]], 0, 'Bo'],
    ['the viewer', [[seat(0), false]], 0, 'you'],
    ['a card of another', [[card(10), false]], 0, "Bo's Hill Giant"],
    ['a card of a name that ends in s', [[card(11), false]], 0, "Silas' Wind Drake"],
    ['a card of the viewer', [[card(12), false]], 0, 'your Serra Angel'],
    ['the same card seen by a spectator', [[card(12), false]], null, "Ana's Serra Angel"],
    ['a card without a name', [[card(13), false]], 0, "Di's card"],
    ['a card not in view', [[card(99), false]], 0, 'a card'],
    [
      'three targets',
      [
        [card(10), false],
        [seat(3), false],
        [card(12), false],
      ],
      0,
      "Bo's Hill Giant, Di +1",
    ],
    [
      'one of two gone',
      [
        [card(10), true],
        [card(12), false],
      ],
      0,
      'your Serra Angel',
    ],
    ['all gone', [[card(10), true]], 0, 'no legal target'],
  ])('names %s', (_what, targets, viewer, words) => {
    expect(ownedTargets(entry(targets), table, viewer, name)).toBe(words)
  })
})

describe('stackWords', () => {
  const copies = (from: number, count: number, extra: Partial<ObjectView> = {}): ObjectView[] =>
    Array.from({ length: count }, (_, place) => item(from + place, extra))
  it.each<[string, readonly ObjectView[], string, string]>([
    ['an empty stack', [], '', ''],
    ['an ability alone', [item(1)], 'You gain 1 life.', ''],
    [
      'a keyword alone',
      [item(1, { rules_text: 'Storm' })],
      'Storm: copy it for each spell cast before it this turn. You may choose new targets for the copies.',
      '',
    ],
    ['an ability without words', [item(1, { rules_text: undefined })], '', ''],
    ['a spell alone', [spell(1, 'Shock')], '', ''],
    ['an ability over a spell', [item(1), spell(2, 'Shock')], 'You gain 1 life.', 'Shock'],
    ['a spell over a run of triggers', [spell(1, 'Shock'), ...copies(2, 6)], '', 'Soul Warden ×6'],
    [
      'an ability over a crowd',
      [item(1, { rules_text: '{T}: Scry 1.' }), ...copies(2, 3), spell(5, 'Shock'), spell(6, 'Opt')],
      'Scry 1.',
      'Soul Warden ×3, then 2 more',
    ],
    ['equal triggers alone', copies(1, 4), 'You gain 1 life.', ''],
  ])('says of %s', (_what, stack, says, next) => {
    const objects = byId(stack)
    expect(
      stackWords(
        groupStack(
          stack.map(({ id }) => id),
          objects,
        ),
        objects,
      ),
    ).toEqual({ says, next })
  })
})
