// Goal: the target prompt's words are right for every count the engine can ask (one, up to some, a range), every stage of the choice (nothing, too few, enough, full), every source (a spell, a triggered ability, one the view does not hold) and every place an object can be (battlefield, stack, a graveyard, hand, exile); equal targets share a key and a list holds each target once; a most for the total mana value lets in only a target that keeps the chosen total within it.
import { describe, expect, it } from 'vitest'
import type { Target } from '@/protocol/generated'
import { card } from '@/test-utils/cards'
import {
  opponentsFirst,
  boundsWords,
  countedSentence,
  distinctTargets,
  fitsTaxes,
  fitsTotal,
  likelySeats,
  objectWords,
  possessive,
  sameTarget,
  subjectWords,
  targetKey,
  targetsSentence,
  totalWords,
} from './targetText'

const NAMES = ['Ana', 'Bo', 'Cy', 'You']
const seatName = (seat: number): string => NAMES[seat] ?? `Seat ${seat + 1}`
const object = (id: number, counter = 0): Target => ({ Object: { id, counter } })

describe('boundsWords', () => {
  it.each([
    [1, 1, '1 target'],
    [2, 2, '2 targets'],
    [0, 1, 'up to 1 target'],
    [0, 3, 'up to 3 targets'],
    [1, 3, '1 to 3 targets'],
    [2, 4, '2 to 4 targets'],
  ])('%i to %i reads "%s"', (min, max, words) => {
    expect(boundsWords(min, max)).toBe(words)
  })
})

describe('targetsSentence', () => {
  const asked = { subject: 'Lightning Bolt', wording: 'target creature or planeswalker' }
  it.each([
    [
      'nothing chosen',
      { ...asked, min: 1, max: 1, chosen: 0 },
      'Lightning Bolt: choose target creature or planeswalker.',
    ],
    [
      'what happens to the target',
      { ...asked, question: 'Deal 3 damage to any target.', min: 1, max: 1, chosen: 0 },
      'Lightning Bolt: Deal 3 damage to any target.',
    ],
    [
      'a question and one of two chosen',
      { ...asked, question: 'Exile two target creatures.', min: 2, max: 2, chosen: 1 },
      'Lightning Bolt: 1 of 2 targets chosen. Choose 1 more.',
    ],
    [
      'no words from the engine',
      { subject: 'Doom Blade', wording: '', min: 1, max: 1, chosen: 0 },
      'Doom Blade: choose 1 target.',
    ],
    [
      'no words and a range',
      { subject: 'Fire', wording: '', min: 0, max: 2, chosen: 0 },
      'Fire: choose up to 2 targets.',
    ],
    [
      'the one target chosen',
      { ...asked, min: 1, max: 1, chosen: 1 },
      'Lightning Bolt: 1 target chosen. Confirm the target, or choose another.',
    ],
    [
      'too few chosen',
      { subject: 'Fire', wording: '', min: 3, max: 4, chosen: 1 },
      'Fire: 1 of 3 targets chosen. Choose 2 more.',
    ],
    [
      'enough chosen with room for more',
      { subject: 'Fire', wording: '', min: 1, max: 3, chosen: 1 },
      'Fire: 1 target chosen. Confirm the targets, or choose up to 2 more.',
    ],
    [
      'the most chosen',
      { subject: 'Fire', wording: '', min: 0, max: 2, chosen: 2 },
      'Fire: 2 targets chosen. Confirm the targets, or take one back.',
    ],
    [
      'up to some and none chosen yet',
      { subject: 'Fire', wording: 'up to two target creatures', min: 0, max: 2, chosen: 0 },
      'Fire: choose up to two target creatures.',
    ],
  ])('says, with %s, "%s"', (_stage, input, sentence) => {
    expect(targetsSentence(input)).toBe(sentence)
  })
})

describe('possessive', () => {
  it.each([
    ['Mulldrifter', "Mulldrifter's"],
    ['Grizzly Bears', "Grizzly Bears'"],
    ['Bo', "Bo's"],
    ['Elf 2', "Elf 2's"],
  ])('turns %s into %s', (name, words) => {
    expect(possessive(name)).toBe(words)
  })
})

describe('subjectWords', () => {
  it.each([
    ['Lightning Bolt', false, 'Lightning Bolt'],
    ['Mulldrifter', true, "Mulldrifter's ability"],
    ['Grizzly Bears', true, "Grizzly Bears' ability"],
    [undefined, false, 'Your spell'],
    [undefined, true, 'A triggered ability'],
  ])('names %s (triggered: %s) as "%s"', (name, triggered, subject) => {
    expect(subjectWords(name, triggered)).toBe(subject)
  })
})

describe('objectWords', () => {
  it.each([
    ['a creature on the battlefield', card({ controller: 1 }), 'Grizzly Bears 2/2 (Bo)'],
    ['a land', card({ name: 'Forest', power: null, toughness: null, controller: 0 }), 'Forest (Ana)'],
    ['a spell on the stack', card({ zone: 'Stack', controller: 2 }), 'Grizzly Bears 2/2 (on the stack, Cy)'],
    [
      'a card in a graveyard',
      card({ zone: { Graveyard: 1 }, owner: 1 }),
      "Grizzly Bears 2/2 (in Bo's graveyard)",
    ],
    [
      "a card in the reader's own graveyard",
      card({ zone: { Graveyard: 3 } }),
      'Grizzly Bears 2/2 (in your graveyard)',
    ],
    ['a card in a hand', card({ zone: { Hand: 0 } }), "Grizzly Bears 2/2 (in Ana's hand)"],
    ['a card in a library', card({ zone: { Library: 2 } }), "Grizzly Bears 2/2 (in Cy's library)"],
    ['a card in exile', card({ zone: 'Exile' }), 'Grizzly Bears 2/2 (in exile)'],
    ['a card in a command zone', card({ zone: { Command: 1 } }), "Grizzly Bears 2/2 (in Bo's command zone)"],
    [
      'an ability on the stack',
      card({ zone: 'Stack', kind: 'Ability', power: null, toughness: null, controller: 1 }),
      "Grizzly Bears' ability (on the stack, Bo)",
    ],
  ])('names %s', (_what, view, words) => {
    expect(objectWords(view, view.name, seatName)).toBe(words)
  })

  it('uses the name it is given, which the prompt numbers when two objects share one', () => {
    expect(objectWords(card({ controller: 1 }), 'Grizzly Bears 2', seatName)).toBe('Grizzly Bears 2 2/2 (Bo)')
  })
})

describe('targets', () => {
  it('give equal targets one key and tell players from objects and a new object from the old one', () => {
    expect(targetKey({ Player: 1 })).toBe(targetKey({ Player: 1 }))
    expect(sameTarget({ Player: 1 }, { Player: 1 })).toBe(true)
    expect(sameTarget({ Player: 1 }, { Player: 2 })).toBe(false)
    expect(sameTarget({ Player: 1 }, object(1))).toBe(false)
    expect(sameTarget(object(5), object(5))).toBe(true)
    expect(sameTarget(object(5), object(5, 1))).toBe(false)
    expect(sameTarget(object(5), object(6))).toBe(false)
  })

  it('are listed once each, in the order they first appear', () => {
    const list = [{ Player: 2 }, object(7), { Player: 2 }, object(3), object(7), object(7, 1)]
    expect(distinctTargets(list)).toEqual([{ Player: 2 }, object(7), object(3), object(7, 1)])
  })
})

describe('taxes on targets', () => {
  // Two taxes of two mana each on 1 and 2, one of three life shared by 3 and 4, with two mana and three life to spare.
  const why = {
    Ce8Capped: {
      mana: 2,
      life: 3,
      taxes: [
        { mana: 2, life: 0, on: [object(1)] },
        { mana: 2, life: 0, on: [object(2)] },
        { mana: 0, life: 3, on: [object(3), object(4)] },
      ],
    },
  }

  it.each<[string, Target[], Target, boolean]>([
    ['a first taxed target', [], object(1), true],
    ['a second whose tax goes over', [object(1)], object(2), false],
    ['one that costs nothing more', [object(1)], object(5), true],
    ['one taxed in life beside one taxed in mana', [object(1)], object(3), true],
    ['two that share a tax', [object(3)], object(4), true],
    ['one already chosen, to take back', [object(1)], object(1), true],
  ])('lets %s in or not', (_, chosen, target, fits) => {
    expect(fitsTaxes(why, chosen, target)).toBe(fits)
    expect(fitsTaxes('Ce8Taxed', chosen, target)).toBe(true)
  })
})

describe('a total mana value', () => {
  const legal = [object(1), object(2), object(3)]
  const rule = { most: 3, values: [1, 2, 3] }

  it.each<[string, Target[], Target, boolean]>([
    ['a first target that fits', [], object(3), true],
    ['a second that keeps the total', [object(1)], object(2), true],
    ['a second that goes over', [object(1)], object(3), false],
    ['one already chosen, to take back', [object(1), object(2)], object(1), true],
  ])('lets %s in or not', (_, chosen, target, fits) => {
    expect(fitsTotal(legal, rule, chosen, target)).toBe(fits)
  })

  it('is told with the chosen total, and a prompt without one says nothing and takes anything', () => {
    expect(totalWords(legal, rule, [object(1), object(2)])).toBe('Total mana value 3 of at most 3.')
    expect(totalWords(legal, undefined, [object(1)])).toBe('')
    expect(fitsTotal(legal, undefined, [object(3)], object(2))).toBe(true)
  })
})

describe('targets that say what X is', () => {
  it.each<[number, boolean, string]>([
    [0, false, 'Curse: choose X target creatures, up to 3. X is how many you choose.'],
    [0, true, 'Curse: choose X target creatures, up to 3.'],
    [2, true, 'Curse: X is 2. Confirm, or choose up to 1 more.'],
    [3, false, 'Curse: X is 3.'],
  ])('with %i chosen (brief: %s) read %j', (chosen, brief, words) => {
    expect(countedSentence('Curse', 'X target creatures', chosen, 3, brief)).toBe(words)
  })
})

describe('opponentsFirst', () => {
  it.each([
    [[0, 1], 0, [], [1, 0]],
    [[0, 1], 1, [], [0, 1]],
    [[0, 1, 2, 3], 1, [], [2, 3, 0, 1]],
    [[0, 3], 3, [], [0, 3]],
    [[1, 2], 0, [], [1, 2]],
    [[0, 1], null, [], [0, 1]],
    [[0, 1, 2, 3], 0, [2], [1, 3, 2, 0]],
    [[0, 1, 2, 3], 3, [1], [0, 2, 1, 3]],
  ])('puts seats %j as seat %s with allies %j sees them at %j', (seats, self, allies, order) => {
    const players = seats.map((Player) => ({ Player }))
    expect(opponentsFirst(players, self, allies).map(({ Player }) => Player)).toEqual(order)
  })
})

describe('likelySeats', () => {
  it.each([
    [true, [0, 1, 0, 2, 1], 0, [], [1, 2, 0]],
    [true, [0, 1, 2, 3], 1, [3], [2, 0, 3, 1]],
    [true, [1], 0, [], [1]],
    [false, [0, 1, 2], 0, [], []],
  ])('harm %s of seats %j seen by %s with allies %j names %j', (harms, seats, self, allies, order) => {
    expect(likelySeats(harms, seats, self, allies)).toEqual(order)
  })
})
