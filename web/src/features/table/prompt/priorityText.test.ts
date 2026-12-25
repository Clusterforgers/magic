/** Goal: the Priority prompt tells the player in plain words what they may do (play a land, cast a spell, use an ability, unlock a door, pass), names tapping for mana only where it is all there is to do, says when they are responding to a spell on the stack in a sentence two lines of the narrow dock hold, and groups mana abilities by permanent. */
import { describe, expect, it } from 'vitest'
import type { ManaOption, PriorityOptions } from '@/protocol/generated'
import { byHandText, manaByPermanent, priorityText } from './priorityText'
import type { StackTop } from './priorityText'

const NAMES = ['Ana', 'Bo', 'Cy']
const name = (seat: number): string => NAMES[seat] ?? `Seat ${seat}`
const options = (over: Partial<PriorityOptions> = {}): PriorityOptions => ({
  playable_lands: [],
  castable: [],
  mana_abilities: [],
  can_act: false,
  can_pass: true,
  ...over,
})
const mana: ManaOption = { source: { object: 5, ability: 0 }, produces: 'Green' }
const bolt: StackTop = { name: 'Lightning Bolt', controller: 0 }
const growth: StackTop = { name: 'Giant Growth', controller: 1 }

describe('priorityText', () => {
  it.each([
    ['nothing to do', options(), null, 'Nothing to play; pass to go on.'],
    ['a land', options({ playable_lands: [1] }), null, 'Play a land, or pass.'],
    ['a spell', options({ castable: [1] }), null, 'Cast a spell, or pass.'],
    ['mana', options({ mana_abilities: [mana] }), null, 'Nothing to play; pass to go on.'],
    ['an ability', options({ abilities: [{ object: 7, ability: 0 }] }), null, 'Use an ability, or pass.'],
    [
      'an ability and mana',
      options({ abilities: [{ object: 7, ability: 0 }], mana_abilities: [mana] }),
      null,
      'Use an ability, or pass.',
    ],
    [
      'a door to unlock',
      options({ unlockable: [{ card: 8, face: 1, name: 'Grand Entryway', land: false }] }),
      null,
      'Unlock a door, or pass.',
    ],
    [
      'an ability over a stack',
      options({ abilities: [{ object: 7, ability: 0 }] }),
      growth,
      "Responding to Bo's Giant Growth: use an ability, or let it resolve.",
    ],
    [
      'a land and a spell',
      options({ playable_lands: [1], castable: [2] }),
      null,
      'Play a land or cast a spell, or pass.',
    ],
    [
      'everything',
      options({ playable_lands: [1], castable: [2], mana_abilities: [mana] }),
      null,
      'Play a land or cast a spell, or pass.',
    ],
    ['a land but no pass', options({ playable_lands: [1], can_pass: false }), null, 'Play a land.'],
    ['no move at all', options({ can_pass: false }), null, 'No legal move.'],
    [
      'your own spell on the stack',
      options({ castable: [2] }),
      bolt,
      'Responding to your Lightning Bolt: cast a spell, or let it resolve.',
    ],
    [
      'an opponent spell on the stack',
      options({ castable: [2], mana_abilities: [mana] }),
      growth,
      "Responding to Bo's Giant Growth: cast a spell, or let it resolve.",
    ],
    [
      'a stack and nothing to cast',
      options(),
      growth,
      "Responding to Bo's Giant Growth: nothing to play; let it resolve.",
    ],
    [
      'a stack and no pass',
      options({ castable: [2], can_pass: false }),
      bolt,
      'Responding to your Lightning Bolt: cast a spell.',
    ],
  ])('says it for %s', (_name, given, top, expected) => {
    expect(priorityText(given, top, 0, name)).toBe(expected)
  })

  it.each([
    ['nothing to do', options(), null],
    ['a land and a spell', options({ playable_lands: [1], castable: [2] }), null],
    ['no pass', options({ can_pass: false }), null],
    ['your own spell on the stack', options({ castable: [2] }), bolt],
    ['an opponent spell on the stack', options(), growth],
  ])(
    'names the card to apply by hand and says to continue at the by-hand window whatever the options: %s',
    (_name, given, top) => {
      expect(priorityText(given, top, 0, name, 'Sol Ring')).toBe(byHandText('Sol Ring'))
      expect(byHandText('Sol Ring')).toBe("Apply Sol Ring's text by hand, then continue.")
      expect(priorityText(given, top, 0, name, null)).toBe(priorityText(given, top, 0, name))
    },
  )
})

describe('manaByPermanent', () => {
  it('groups abilities by permanent, keeping the order of the options', () => {
    const second: ManaOption = { source: { object: 5, ability: 1 }, produces: 'Red' }
    const other: ManaOption = { source: { object: 9, ability: 0 }, produces: 'Blue' }
    const grouped = manaByPermanent([mana, other, second])
    expect([...grouped.keys()]).toEqual([5, 9])
    expect(grouped.get(5)).toEqual([mana, second])
    expect(grouped.get(9)).toEqual([other])
  })

  it('is empty without mana abilities', () => {
    expect(manaByPermanent([]).size).toBe(0)
  })
})
