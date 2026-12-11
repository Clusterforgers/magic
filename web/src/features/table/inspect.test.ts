// Goal: the preview's text says each thing once: an activated ability and a clause played by hand mark the printed line they are instead of adding a line, a basic land's reminder is its one rule, "Taps for" is left out where a line already says it, a keyword that stands alone on a line takes its reminder there, and the state chips tell only what the printed card does not (a moved size against the printed one, counters, loyalty, damage and what the card is doing).
import { describe, expect, it } from 'vitest'
import type { ManualClause, ObjectView } from '@/protocol/generated'
import { permanent } from '@/test-utils/cards'
import { keywordNotes, manaSaid, plainLine, rulesOf, stateFacts } from './inspect'
import type { PrintedNumbers } from './inspect'
import type { Gives } from './manaMade'
import type { ActivatedLine } from './previewText'

const card = (over: Partial<ObjectView> = {}): ObjectView => permanent({}, { abilities: [], ...over })

const ability = (text: string, now = false, keyword?: string): ActivatedLine => ({
  key: text,
  text,
  now,
  ...(keyword === undefined ? {} : { keyword }),
})

const clause = (text: string): ManualClause => ({ text, reason: 'The game cannot flip coins for a card.' })

const gives = (ways: Gives['ways'], any = false): Gives => ({ any, ways, cost: [], sacrifice: false })

describe('plainLine', () => {
  it.each<[string, string]>([
    ['Equip {1} ({1}: Attach to target creature you control.)', 'equip {1}'],
    ['−2: Draw a card.', '-2: draw a card'],
    ['  Flying,   vigilance ', 'flying, vigilance'],
    ['({T}: Add {G}.)', ''],
  ])('%s', (text, plain) => {
    expect(plainLine(text)).toBe(plain)
  })
})

describe('the rules of a card with printed text', () => {
  it.each<[string, string, ActivatedLine[], string[], boolean[], number]>([
    ['a basic land: the reminder is the rule', '({T}: Add {G}.)', [], ['{T}: Add {G}.'], [false], 0],
    [
      'an activated ability marks its printed line',
      'Flying\n{2}, {T}: Draw a card.',
      [ability('{2}, {T}: Draw a card.', true)],
      ['Flying', '{2}, {T}: Draw a card.'],
      [false, true],
      0,
    ],
    [
      'another wording of the effect is found by its cost',
      '{1}{G}: This creature gets +1/+1 until end of turn.',
      [ability('{1}{G}: Grizzly Bears gets +1/+1 until end of turn.', true)],
      ['{1}{G}: This creature gets +1/+1 until end of turn.'],
      [true],
      0,
    ],
    [
      'a keyword ability takes the line of its keyword, with its cost and effect',
      'Equipped creature gets +2/+0.\nEquip {1} ({1}: Attach to target creature you control. Equip only as a sorcery.)',
      [ability('Equip {1} ({1}: Attach to target creature you control.)', true, 'Equip {1}')],
      ['Equipped creature gets +2/+0.', 'Equip {1} ({1}: Attach to target creature you control.)'],
      [false, true],
      0,
    ],
    [
      'loyalty abilities line up by their cost, whatever the minus sign',
      '+1: Draw a card.\n−2: Target player mills two cards.',
      [ability('+1: Draw a card.'), ability('-2: Target player mills two cards.', true)],
      ['+1: Draw a card.', '−2: Target player mills two cards.'],
      [false, true],
      0,
    ],
    [
      'an ability the card does not print is listed apart',
      'Flying',
      [ability('{T}: Add {G}.', true)],
      ['Flying'],
      [false],
      1,
    ],
    [
      'two abilities of one cost are not guessed at',
      '{T}: Draw a card.\n{T}: Gain 1 life.',
      [ability('{T}: Scry 1.')],
      ['{T}: Draw a card.', '{T}: Gain 1 life.'],
      [false, false],
      1,
    ],
  ])('%s', (_case, printed, activated, texts, now, extra) => {
    const rules = rulesOf(card(), printed, activated, [])
    expect(rules.lines.map((line) => line.text)).toEqual(texts)
    expect(rules.lines.map((line) => line.now)).toEqual(now)
    expect(rules.extra).toHaveLength(extra)
    const said = [
      ...rules.lines.map((line) => plainLine(line.text)),
      ...rules.extra.map((line) => plainLine(line.text)),
    ]
    expect(new Set(said).size).toBe(said.length)
  })

  it('gives a reminder that closes a line apart from the line', () => {
    const [line] = rulesOf(card(), 'Vigilance (Attacking doesn’t cause this creature to tap.)', [], []).lines
    expect(line?.text).toBe('Vigilance')
    expect(line?.reminder).toBe('Attacking doesn’t cause this creature to tap.')
  })

  it.each<[string, string, string, number | null, number]>([
    [
      'the clause is the line',
      'Flying\nWhenever this creature attacks, flip a coin.',
      'Whenever this creature attacks, flip a coin.',
      1,
      0,
    ],
    [
      'the clause is a part of the line',
      'When this enters, flip a coin. If you win, draw a card.',
      'flip a coin',
      0,
      0,
    ],
    ['the clause is not on this face', 'Flying', 'Roll a die.', null, 1],
  ])('marks the printed line of a clause played by hand: %s', (_case, printed, text, at, unplaced) => {
    const rules = rulesOf(card(), printed, [], [clause(text)])
    expect(rules.lines.findIndex((line) => line.hand !== null)).toBe(at ?? -1)
    expect(rules.unplaced).toHaveLength(unplaced)
  })
})

describe('the rules of a card without printed text', () => {
  const forest = card({
    abilities: [{ Mana: { produces: 'Green' } }, { Mana: { produces: 'Green' } }] as never,
  })

  it('lists its mana abilities once, and none while "Taps for" tells them', () => {
    expect(rulesOf(forest, null, [], []).lines.map((line) => line.text)).toEqual(['{T}: Add {G}.'])
    expect(rulesOf(forest, null, [], [], true).lines).toEqual([])
  })

  it('lists every activated ability and clause apart', () => {
    const rules = rulesOf(card(), null, [ability('{1}: Draw a card.', true)], [clause('Flip a coin.')])
    expect(rules.lines).toEqual([])
    expect(rules.extra.map((line) => line.text)).toEqual(['{1}: Draw a card.'])
    expect(rules.unplaced.map((each) => each.text)).toEqual(['Flip a coin.'])
  })
})

describe('manaSaid', () => {
  it.each<[string, string | null, Gives, boolean]>([
    [
      'a basic land says it',
      '({T}: Add {G}.)',
      gives([{ made: ['Green'], cost: [], sacrifice: false }]),
      true,
    ],
    [
      'Sol Ring says it',
      '{T}: Add {C}{C}.',
      gives([{ made: ['Colorless', 'Colorless'], cost: [], sacrifice: false }]),
      true,
    ],
    [
      'a land of the commander’s colours does not',
      '{T}: Add one mana of any color in your commander’s color identity.',
      gives([
        { made: ['White'], cost: [], sacrifice: false },
        { made: ['Blue'], cost: [], sacrifice: false },
      ]),
      false,
    ],
    ['any colour is said in words', '{T}: Add one mana of any color.', gives([], true), true],
    [
      'a card without printed text says nothing',
      null,
      gives([{ made: ['Green'], cost: [], sacrifice: false }]),
      false,
    ],
  ])('%s', (_case, printed, made, said) => {
    expect(manaSaid(made, rulesOf(card(), printed, [], [], true))).toBe(said)
  })
})

describe('keywordNotes', () => {
  it.each<[string, string | null, string[], string[], (string | null)[]]>([
    ['a keyword alone on its line takes its reminder there', 'Flying', ['Flying'], [], ['present']],
    [
      'keywords that share a line are explained under it',
      'Flying, vigilance',
      ['Flying', 'Vigilance'],
      ['Flying', 'Vigilance'],
      [null],
    ],
    [
      'a printed reminder is not said again',
      'Vigilance (Attacking doesn’t cause this creature to tap.)',
      ['Vigilance'],
      [],
      ['present'],
    ],
    [
      'a keyword of a card without text is named',
      null,
      ['Flying', 'Horsemanship of old'],
      ['Flying', 'Horsemanship of old'],
      [],
    ],
    ['a card without a keyword has none', 'Draw a card.', [], [], [null]],
  ])('%s', (_case, printed, keywords, titles, reminders) => {
    const object = card({ keywords })
    const rules = rulesOf(object, printed, [], [])
    const notes = keywordNotes(object, rules)
    expect(notes.map((note) => note.title)).toEqual(titles)
    expect(rules.lines.map((line) => (line.reminder === null ? null : 'present'))).toEqual(reminders)
    // Nothing is explained twice.
    expect(new Set(notes.map((note) => note.title)).size).toBe(notes.length)
  })
})

describe('stateFacts', () => {
  const printed = (power: string, toughness: string): PrintedNumbers => ({
    power,
    toughness,
    loyalty: null,
    defense: null,
  })

  it.each<[string, Partial<ObjectView>, PrintedNumbers | null, string[], string[]]>([
    ['a creature as printed has nothing to tell', { power: 2, toughness: 2 }, printed('2', '2'), [], []],
    [
      'a grown creature against its print',
      { power: 5, toughness: 5 },
      printed('2', '2'),
      ['5/5 printed 2/2'],
      ['up'],
    ],
    ['a shrunk one', { power: 1, toughness: 1 }, printed('2', '2'), ['1/1 printed 2/2'], ['down']],
    ['a size no print is known for', { power: 3, toughness: 3 }, null, ['3/3'], ['plain']],
    ['a printed star tells nothing to compare', { power: 4, toughness: 4 }, printed('*', '*'), [], []],
    [
      'a token against the numbers it was made with',
      { kind: 'Token', power: 2, toughness: 2, printed_power: 1, printed_toughness: 1 },
      null,
      ['2/2 printed 1/1'],
      ['up'],
    ],
    [
      'counters, each kind once',
      {
        power: 2,
        toughness: 2,
        counters: [
          ['+1/+1', 3],
          [{ Other: 'charge' }, 1],
        ],
      },
      printed('2', '2'),
      ['+1/+1 ×3', 'charge'],
      ['up', 'plain'],
    ],
    [
      'loyalty against the starting number',
      { power: null, toughness: null, types: ['Planeswalker'], counters: [['loyalty', 5]] },
      { power: null, toughness: null, loyalty: '3', defense: null },
      ['Loyalty 5 starts at 3'],
      ['up'],
    ],
  ])('%s', (_case, over, numbers, texts, tones) => {
    const facts = stateFacts(card(over), numbers, null)
    expect(facts.map((fact) => (fact.was === undefined ? fact.text : `${fact.text} ${fact.was}`))).toEqual(
      texts,
    )
    expect(facts.map((fact) => fact.tone)).toEqual(tones)
  })

  it('tells what the permanent is doing, lethal damage as a danger, each once', () => {
    const object = permanent(
      { tapped: true, damage: 2, summoning_sick: true },
      { power: 2, toughness: 2, abilities: [] },
    )
    const facts = stateFacts(object, printed('2', '2'), 'attacking')
    expect(facts.map((fact) => fact.text)).toEqual([
      'Tapped',
      'Summoning sick',
      '2 damage, enough to destroy it',
      'Attacking',
    ])
    expect(facts.find((fact) => fact.key.includes('damage'))?.tone).toBe('danger')
    expect(new Set(facts.map((fact) => fact.key)).size).toBe(facts.length)
  })
})
