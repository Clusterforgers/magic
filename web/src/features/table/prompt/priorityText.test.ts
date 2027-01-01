/** Goal: the Priority prompt tells the player in plain words what they may do (play a land, cast a spell, use an ability, take a special action, unlock a door, pass), names tapping for mana only where it is all there is to do, says at what moment of another player's turn they are asked and when they are responding to a spell on the stack in a sentence two lines of the narrow dock hold, and groups mana abilities by permanent. */
import { describe, expect, it } from 'vitest'
import type { AttackTarget, ManaOption, PriorityOptions, StateView } from '@/protocol/generated'
import { byHandText, manaByPermanent, momentLead, priorityLead, priorityText } from './priorityText'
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
  it.each<[Partial<PriorityOptions>, string]>([
    [{ foretellable: [1] }, 'Foretell a card, or go on.'],
    [{ suspendable: [1] }, 'Suspend a card, or go on.'],
    [{ plottable: [1] }, 'Plot a card, or go on.'],
    [{ r120_discardable: [1] }, 'Discard a card, or go on.'],
    [{ turnable: [1] }, 'Turn a card face up, or go on.'],
    [
      { faces: [{ card: 1, face: 1, name: 'Ember', land: false, prepared: true }] },
      'Cast a spell, or go on.',
    ],
    [{ castable: [2], foretellable: [1] }, 'Cast a spell or foretell a card, or go on.'],
  ])('names a special action, never "nothing to play" beside it (%#)', (over, expected) => {
    expect(priorityText(options(over), null, 0, name)).toBe(expected)
  })

  it.each([
    [options(), null, ': too little mana', 'No play: too little mana.'],
    [
      options(),
      growth,
      ' at instant speed',
      "Responding to Bo's Giant Growth: nothing to play at instant speed; let it resolve.",
    ],
    [options({ castable: [1] }), null, ': too little mana', 'Cast a spell, or go on.'],
  ])('says why nothing can be played, and only then (%#)', (offer, top, idle, expected) => {
    expect(priorityText(offer, top, 0, name, null, '', idle)).toBe(expected)
  })

  it.each([
    ['nothing to do', options(), null, 'Nothing to play; go on.'],
    ['a land', options({ playable_lands: [1] }), null, 'Play a land, or go on.'],
    ['a spell', options({ castable: [1] }), null, 'Cast a spell, or go on.'],
    ['mana', options({ mana_abilities: [mana] }), null, 'Nothing to play; go on.'],
    ['an ability', options({ abilities: [{ object: 7, ability: 0 }] }), null, 'Use an ability, or go on.'],
    [
      'an ability and mana',
      options({ abilities: [{ object: 7, ability: 0 }], mana_abilities: [mana] }),
      null,
      'Use an ability, or go on.',
    ],
    [
      'a door to unlock',
      options({ unlockable: [{ card: 8, face: 1, name: 'Grand Entryway', land: false }] }),
      null,
      'Unlock a door, or go on.',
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
      'Play a land or cast a spell, or go on.',
    ],
    [
      'everything',
      options({ playable_lands: [1], castable: [2], mana_abilities: [mana] }),
      null,
      'Play a land or cast a spell, or go on.',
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
      'an ability of your card on the stack',
      options({ castable: [2] }),
      { ...bolt, ability: true },
      'Responding to your Lightning Bolt ability: cast a spell, or let it resolve.',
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

describe('the moment a seat is asked at', () => {
  const at = (step: string, active: number, attacked: AttackTarget[], teams?: object): StateView =>
    ({
      turn: { step, active },
      combat: { attackers: attacked.map((target, object) => ({ object, target })) },
      house_rules: teams === undefined ? undefined : { teams },
    }) as never
  const walker = {
    50: { id: 50, controller: 1 },
    60: { id: 60, controller: 2, name: 'Invasion of Zendikar' },
  } as never
  const [you, bo, cy] = [{ Player: 0 }, { Player: 1 }, { Player: 2 }]
  const giants = { mode: 'two_headed_giant', seats: [0, 1, 0, 1] }

  it.each<[string, StateView | null, string]>([
    ['no table', null, ''],
    ['your main phase', at('Main1', 0, []), ''],
    ["another's main phase", at('Main1', 2, []), ''],
    ['an attack at you', at('DeclareAttackers', 2, [you, you]), 'Cy attacks you: '],
    ['an attack at another', at('DeclareAttackers', 2, [bo]), 'Cy attacks Bo: '],
    [
      'an attack at you and at a battle of the attacker',
      at('DeclareAttackers', 2, [you, { Planeswalker: 60 }]),
      'Cy attacks you and Invasion of Zendikar: ',
    ],
    ['an attack at both, you first', at('DeclareAttackers', 2, [bo, you]), 'Cy attacks you and Bo: '],
    ['an attack at three', at('DeclareAttackers', 3, [cy, bo, you]), 'Seat 3 attacks you, Bo and Cy: '],
    [
      'an attack at all of six',
      at(
        'DeclareAttackers',
        5,
        [0, 1, 2, 3].map((Player) => ({ Player })),
      ),
      'Seat 5 attacks you and 3 others: ',
    ],
    ['a planeswalker of another', at('DeclareAttackers', 2, [{ Planeswalker: 50 }]), 'Cy attacks Bo: '],
    ['no attack', at('DeclareAttackers', 2, []), ''],
    ['your own attack', at('DeclareAttackers', 0, [bo]), ''],
    ['the attack of your Two-Headed Giant team', at('DeclareAttackers', 2, [bo], giants), ''],
    ['blocks that are declared', at('DeclareBlockers', 2, [bo]), 'Before damage: '],
    ['blocks in your own combat', at('DeclareBlockers', 0, [bo]), 'Before damage: '],
    ["the end of another's turn", at('End', 2, []), "End of Cy's turn: "],
    ['the end of your turn', at('End', 0, []), ''],
  ])('leads the sentence at %s', (_what, view, expected) => {
    const lead = momentLead(view, walker, 0, name)
    expect(lead).toBe(expected)
    const said = priorityText(options({ castable: [2] }), null, 0, name, null, lead)
    expect(said).toBe(lead === '' ? 'Cast a spell, or go on.' : `${lead}cast a spell, or go on.`)
    // What is on the stack is the nearer reason.
    expect(priorityLead(growth, 0, name, lead)).toBe("Responding to Bo's Giant Growth: ")
  })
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
