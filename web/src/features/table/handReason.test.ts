// Goal: a hand card the priority offer leaves out gets a note with the server's reason when the offer names one, else the reason the table can tell from public state (sorcery speed outside the viewer's main phase or with a spell on the stack, a land after the land of the turn, a spell that costs more than every source and the pool could make) and "not now" otherwise, a card outside the hand the server names gets its note too, a card whose ninjutsu waits says when it works, a card blocked by a rule is labelled by that rule and keeps its source for the press, an offered card gets none, and every reason has a label and a line.
import { describe, expect, it } from 'vitest'
import { must } from '@/test-utils/batches'
import { ME, miniView, momentOf, MY_FOREST, MY_HAND_CARD } from '@/test-utils/miniTable'
import type { ManaCost, ObjectView, PriorityOptions, StateView, Why } from '@/protocol/generated'
import {
  blockerOf,
  handNotes,
  idleWords,
  ninjutsuNotes,
  manaAtHand,
  REASON_WORDS,
  reasonLabel,
  unplayableReason,
} from './handReason'
import type { Blocker } from './prompt/marks'
import type { HandReason, Unplayable } from './handReason'

const NONE: PriorityOptions = {
  playable_lands: [],
  castable: [],
  mana_abilities: [],
  can_act: false,
  can_pass: true,
}

/** Mana abilities of `sources` permanents, the first with a second ability that makes two. */
const sources = (count: number): PriorityOptions => ({
  ...NONE,
  mana_abilities: Array.from({ length: count }, (_, index) => ({
    source: { object: 100 + index, ability: 0 },
    produces: 'Green' as const,
  })),
})

const generic = (amount: number): ManaCost => [{ Generic: amount }]

interface Table {
  own: boolean
  step: 'Main1' | 'Main2' | 'Upkeep' | 'DeclareAttackers'
  stack: number
  lands: number
}

const MAIN: Table = { own: true, step: 'Main1', stack: 0, lands: 0 }

function viewOf(table: Table): StateView {
  const view = miniView()
  view.turn = { ...view.turn, active: table.own ? ME : 1, step: table.step, lands_played: table.lands }
  view.stack = { count: table.stack, cards: null }
  return view
}

function cardOf(view: StateView, types: ObjectView['types'], over: Partial<ObjectView> = {}): ObjectView {
  const card = must(view.objects.find((object) => object.id === MY_HAND_CARD))
  return { ...card, types, keywords: [], mana_cost: generic(1), ...over }
}

describe('unplayableReason', () => {
  it.each<[string, Table, ObjectView['types'], Partial<ObjectView>, PriorityOptions, HandReason | null]>([
    ['an offered spell', MAIN, ['Creature'], {}, { ...NONE, castable: [MY_HAND_CARD] }, null],
    ['an offered land', MAIN, ['Land'], {}, { ...NONE, playable_lands: [MY_HAND_CARD] }, null],
    [
      'an offered face',
      MAIN,
      ['Creature'],
      {},
      { ...NONE, faces: [{ card: MY_HAND_CARD, face: 1, name: 'Back', land: false }] },
      null,
    ],
    ['a creature on the opponent’s turn', { ...MAIN, own: false }, ['Creature'], {}, sources(5), 'Timing'],
    ['a sorcery in the viewer’s upkeep', { ...MAIN, step: 'Upkeep' }, ['Sorcery'], {}, sources(5), 'Timing'],
    ['a sorcery while a spell is on the stack', { ...MAIN, stack: 1 }, ['Sorcery'], {}, sources(5), 'Timing'],
    ['a land in combat', { ...MAIN, step: 'DeclareAttackers' }, ['Land'], {}, NONE, 'Timing'],
    [
      'a land after the land of the turn',
      { ...MAIN, step: 'Main2', lands: 1 },
      ['Land'],
      {},
      NONE,
      'LandPlayed',
    ],
    ['a land the offer leaves out for another reason', MAIN, ['Land'], {}, NONE, 'Unknown'],
    [
      'an instant that costs more than the mana at hand',
      { ...MAIN, own: false },
      ['Instant'],
      { mana_cost: generic(4) },
      sources(3),
      'Mana',
    ],
    [
      'a creature with Flash that costs more than the mana at hand',
      { ...MAIN, stack: 1 },
      ['Creature'],
      { keywords: ['Flash'], mana_cost: generic(2) },
      sources(1),
      'Mana',
    ],
    [
      'an instant the mana would pay for',
      { ...MAIN, own: false },
      ['Instant'],
      { mana_cost: generic(3) },
      sources(3),
      'Unknown',
    ],
    [
      'a sorcery in the main phase the mana would pay for',
      MAIN,
      ['Sorcery'],
      { mana_cost: generic(0) },
      NONE,
      'Unknown',
    ],
  ])('%s', (_name, table, types, over, options, reason) => {
    const view = viewOf(table)
    expect(unplayableReason(cardOf(view, types, over), view, options)).toBe(reason)
  })
})

describe('unplayableReason with the server reason', () => {
  const told = (reason: Unplayable): PriorityOptions => ({
    ...sources(5),
    unplayable: [{ card: MY_HAND_CARD, reason }],
  })
  it.each<Unplayable>(['Timing', 'LandPlayed', 'Mana', 'Targets', 'Cost', 'Restricted'])(
    '%s replaces the guess',
    (reason) => {
      // A sorcery in the viewer's main phase with mana to spare: the guess would say "Not now".
      const view = viewOf(MAIN)
      expect(unplayableReason(cardOf(view, ['Sorcery']), view, told(reason))).toBe(reason)
    },
  )

  it('names the reason in the note and its spoken words', () => {
    const view = viewOf(MAIN)
    const { objectsById } = momentOf(view)
    expect([...handNotes(view, objectsById, told('Targets'))]).toEqual([
      [MY_HAND_CARD, { hint: 'No targets', line: 'No legal target', words: 'no targets', blocked: {} }],
    ])
  })

  it('guesses for a card the server does not name', () => {
    const view = viewOf({ ...MAIN, own: false })
    const options = { ...NONE, unplayable: [{ card: 999, reason: 'Cost' as const }] }
    expect(unplayableReason(cardOf(view, ['Creature']), view, options)).toBe('Timing')
  })
})

describe('idleWords', () => {
  const words = (table: Table, kinds: ObjectView['types'][], options: PriorityOptions): string => {
    const view = viewOf(table)
    const cards = kinds.map((types, index) => cardOf(view, types, { id: 500 + index }))
    must(view.players[ME]).hand.cards = cards.map(({ id }) => id)
    return idleWords(view, Object.fromEntries(cards.map((card) => [card.id, card])), options)
  }
  it.each<[string, Table, ObjectView['types'][], PriorityOptions, string]>([
    ['no card', MAIN, [], NONE, ''],
    ['too little mana', MAIN, [['Creature'], ['Instant']], NONE, ': too little mana'],
    ['a second land', { ...MAIN, lands: 1 }, [['Land']], NONE, ': land played'],
    [
      'a second land and too little mana',
      { ...MAIN, lands: 1 },
      [['Land'], ['Creature']],
      NONE,
      ': land played, too little mana',
    ],
    ["another's turn", { ...MAIN, own: false }, [['Land'], ['Creature']], sources(5), ' at instant speed'],
    ['two reasons on another’s turn', { ...MAIN, own: false }, [['Creature'], ['Instant']], NONE, ''],
    ['one card to cast', MAIN, [['Creature'], ['Instant']], { ...NONE, castable: [500] }, ''],
    ['an unknown reason', MAIN, [['Creature']], sources(5), ''],
  ])('%s', (_what, table, kinds, options, expected) => {
    expect(words(table, kinds, options)).toBe(expected)
  })
})

describe('manaAtHand', () => {
  it('counts the pool and one use of each source, at its largest', () => {
    const view = viewOf(MAIN)
    must(view.players[ME]).mana = { counts: [1, 0, 0, 0, 2, 0] }
    const options: PriorityOptions = {
      ...NONE,
      mana_abilities: [
        { source: { object: MY_FOREST, ability: 0 }, produces: 'Green' },
        { source: { object: MY_FOREST, ability: 1 }, produces: 'Green', count: 2 },
        { source: { object: 200, ability: 0 }, produces: 'Red' },
      ],
    }
    expect(manaAtHand(view, options)).toBe(3 + 2 + 1)
  })
})

describe('handNotes', () => {
  it('notes each hand card the offer leaves out, and only those', () => {
    const view = viewOf({ ...MAIN, own: false })
    const { objectsById } = momentOf(view)
    expect([...handNotes(view, objectsById, NONE)]).toEqual([
      [
        MY_HAND_CARD,
        {
          hint: REASON_WORDS.Timing.label,
          line: REASON_WORDS.Timing.line,
          words: 'sorcery speed',
          blocked: {},
        },
      ],
    ])
    expect(handNotes(view, objectsById, { ...NONE, castable: [MY_HAND_CARD] }).size).toBe(0)
  })

  it('labels a card by the rule that blocks it and keeps its source for the press', () => {
    const view = viewOf(MAIN)
    const { objectsById } = momentOf(view)
    const options: PriorityOptions = {
      ...NONE,
      unplayable: [
        {
          card: MY_HAND_CARD,
          reason: 'Restricted',
          why: { ForbiddenBy: { source: 77, name: 'One Voice', limit: 1 } },
        },
      ],
    }
    expect(handNotes(view, objectsById, options).get(MY_HAND_CARD)).toEqual({
      hint: 'One Voice',
      line: 'One Voice: you have cast your spell this turn.',
      words: 'one voice: One Voice: you have cast your spell this turn.',
      blocked: { source: 77, name: 'One Voice' },
    })
  })

  it('notes a card outside the hand the server names (a flashback card, a commander)', () => {
    const view = viewOf({ ...MAIN, own: false })
    const { objectsById } = momentOf(view)
    const options: PriorityOptions = {
      ...NONE,
      unplayable: [
        { card: MY_FOREST, reason: 'Mana', why: { Mana: { cost: generic(4), at_hand: 2, tax: 2 } } },
      ],
    }
    expect(handNotes(view, objectsById, options).get(MY_FOREST)).toMatchObject({
      hint: REASON_WORDS.Mana.label,
      line: 'Needs {4} with {2} commander tax: you have 2 mana available.',
      blocked: {},
    })
  })
})

describe('a card with ninjutsu', () => {
  const note = (keywords: string[], reason: Unplayable, over: Partial<PriorityOptions> = {}) => {
    const view = viewOf({ ...MAIN, step: 'DeclareAttackers' })
    const card = cardOf(view, ['Creature'], { keywords })
    const options = { ...NONE, unplayable: [{ card: MY_HAND_CARD, reason }], ...over }
    return handNotes(view, { [MY_HAND_CARD]: card }, options).get(MY_HAND_CARD)?.hint
  }

  it.each<[string[], Unplayable, string]>([
    [['Ninjutsu'], 'Timing', 'After blocks'],
    [['Commander ninjutsu'], 'Mana', 'After blocks'],
    [['Ninjutsu'], 'Restricted', REASON_WORDS.Restricted.label],
    [['Flying'], 'Timing', REASON_WORDS.Timing.label],
  ])('%j out of reach for %s says "%s"', (keywords, reason, hint) => {
    expect(note(keywords, reason)).toBe(hint)
  })

  it('says the same while attackers are declared, and only of a card with ninjutsu', () => {
    const view = viewOf(MAIN)
    const cards = [['Ninjutsu'], ['Flying']].map((keywords, at) => ({
      ...cardOf(view, ['Creature'], { keywords }),
      id: at,
    }))
    const notes = ninjutsuNotes([...cards, undefined])
    expect([...notes].map(([id, note]) => [id, note.hint])).toEqual([[0, 'After blocks']])
  })

  it('keeps the reason of the cast while its ninjutsu can be used', () => {
    const usable = { abilities: [{ object: MY_HAND_CARD, ability: 0 }] }
    expect(note(['Ninjutsu'], 'Timing', usable)).toBe(REASON_WORDS.Timing.label)
  })
})

describe('reasonLabel and blockerOf', () => {
  it.each<[string, Unplayable, Why | undefined, string, Blocker]>([
    ['a plain reason', 'Mana', undefined, 'Needs mana', {}],
    [
      'a named rule',
      'Restricted',
      { ForbiddenBy: { source: 5, name: 'Silence' } },
      'Silence',
      { source: 5, name: 'Silence' },
    ],
    ['a nameless rule', 'Restricted', { ForbiddenBy: {} }, 'Not allowed', {}],
    [
      'split second',
      'Restricted',
      { SplitSecond: { spell: 9, name: 'Sudden Shock' } },
      'Split second',
      { source: 9, name: 'Sudden Shock' },
    ],
  ])('%s', (_name, reason, why, label, blocker) => {
    expect(reasonLabel(reason, why)).toBe(label)
    expect(blockerOf(why)).toEqual(blocker)
  })
})

describe('REASON_WORDS', () => {
  it.each(Object.entries(REASON_WORDS))('%s has a short label and a line', (_reason, words) => {
    expect(words.label.length).toBeGreaterThan(0)
    expect(words.label.length).toBeLessThanOrEqual(14)
    expect(words.line.length).toBeGreaterThan(words.label.length)
  })
})
