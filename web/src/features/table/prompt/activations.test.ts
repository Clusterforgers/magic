// Goal: which cards the Priority offer lets the viewer activate an ability of, and how each play is worded: only the viewer's own permanents and cards of its own hand, graveyard, exile and command zone, never an opponent's card or a mana ability the payment taps (an announced one is a play), none for a spectator, and the plays of a card in the order land or spell, ability, mana; a cast names its mana cost and what the card is, an ability its cost and effect, and the activation is called by its keyword; and the notes that carry the abilities to the card's name and preview, laid over the hand's reasons; an effect its controller may end by paying is a play on the permanent it changes.
import { describe, expect, it } from 'vitest'
import type {
  AbilityRef,
  ActivatedView,
  ObjectView,
  PriorityAction,
  PriorityOptions,
  Zone,
} from '@/protocol/generated'
import { card } from '@/test-utils/cards'
import type { CardNote, CardNotes } from './marks'
import {
  abilityKey,
  abilityPlays,
  activateWords,
  activationNotes,
  blockedPlays,
  castDetail,
  keywordDoing,
  mergeNotes,
  playsOf,
  spoken,
  toldPlay,
} from './activations'
import type { Play } from './activations'

const ME = 0
const THEM = 1

const options = (abilities: AbilityRef[], over: Partial<PriorityOptions> = {}): PriorityOptions => ({
  playable_lands: [],
  castable: [],
  mana_abilities: [],
  abilities,
  can_act: true,
  can_pass: true,
  ...over,
})

const ref = (object: number, ability = 0): AbilityRef => ({ object, ability })
const worded = (of: AbilityRef, over: Partial<ActivatedView> = {}): ActivatedView => ({
  ability: of,
  cost: '{2}, {T}',
  effect: 'Draw a card.',
  ...over,
})

/** `id` in `zone`, controlled and owned by `seat`, with `activated` as its words. */
function placed(
  id: number,
  zone: Zone,
  seat: number,
  activated?: ActivatedView[],
  over: Partial<ObjectView> = {},
): ObjectView {
  return card({
    id,
    zone,
    owner: seat,
    controller: seat,
    ...(activated === undefined ? {} : { activated }),
    ...over,
  })
}

const table = (...objects: ObjectView[]): Record<number, ObjectView> =>
  Object.fromEntries(objects.map((object) => [object.id, object]))

describe('which cards are offered an ability', () => {
  const cases: [string, ObjectView, number | null, boolean][] = [
    ['your permanent', placed(10, 'Battlefield', ME), ME, true],
    ['your card in your graveyard', placed(10, { Graveyard: ME }, ME), ME, true],
    ['your card in the exile', placed(10, 'Exile', ME), ME, true],
    ['your commander in the command zone', placed(10, { Command: ME }, ME), ME, true],
    ['a permanent you steal', placed(10, 'Battlefield', ME, undefined, { owner: THEM }), ME, true],
    [
      'a permanent of yours someone else controls',
      placed(10, 'Battlefield', THEM, undefined, { owner: ME }),
      ME,
      false,
    ],
    ['an opponent permanent', placed(10, 'Battlefield', THEM), ME, false],
    ['a card in an opponent graveyard', placed(10, { Graveyard: THEM }, THEM), ME, false],
    ['a card in an opponent command zone', placed(10, { Command: THEM }, THEM), ME, false],
    ['a card in your hand', placed(10, { Hand: ME }, ME), ME, true],
    ['a card in an opponent hand', placed(10, { Hand: THEM }, THEM), ME, false],
    [
      'a card in your library, which the offer names only when you may plot it',
      placed(10, { Library: ME }, ME),
      ME,
      true,
    ],
    ['an object on the stack', placed(10, 'Stack', ME), ME, false],
    ['your permanent, seen by a spectator', placed(10, 'Battlefield', ME), null, false],
    ['a card the table does not know', placed(11, 'Battlefield', ME), ME, false],
  ]
  it.each(cases)('%s', (_name, object, seat, offered) => {
    const found = abilityPlays(options([ref(10)]), table(object), seat)
    expect([...found.keys()]).toEqual(offered ? [10] : [])
  })

  it('offers nothing when the offer lists no ability, or leaves the list out', () => {
    const objects = table(placed(10, 'Battlefield', ME))
    expect(abilityPlays(options([]), objects, ME).size).toBe(0)
    expect(abilityPlays({ ...options([]), abilities: undefined }, objects, ME).size).toBe(0)
  })

  it('leaves out an ability the card words as a mana ability, and keeps its other abilities', () => {
    const [mana, draw] = [ref(10, 0), ref(10, 1)]
    const objects = table(
      placed(10, 'Battlefield', ME, [
        worded(mana, { cost: '{T}', effect: 'Add {G}.', mana: true }),
        worded(draw),
      ]),
    )
    const found = abilityPlays(options([mana, draw]), objects, ME)
    expect(found.get(10)?.map((play) => play.action)).toEqual([{ Activate: draw }])
    expect(abilityPlays(options([mana]), objects, ME).size).toBe(0)
  })

  it('keeps an announced mana ability (Vexing Puzzlebox: add one mana, roll a d20) as a play of its own', () => {
    const [roll, search] = [ref(10, 1), ref(10, 2)]
    const words = 'Add one mana of any color. Roll a d20.'
    const objects = table(
      placed(10, 'Battlefield', ME, [
        worded(roll, { cost: '{T}', effect: words, mana: true, announced: true }),
        worded(search, { cost: '{T}, Remove 100 charge counters from Vexing Puzzlebox' }),
      ]),
    )
    const found = abilityPlays(options([roll]), objects, ME)
    const plays = playsOf(10, 'Vexing Puzzlebox', options([roll]), found, [])
    expect(plays.map((play) => play.action)).toEqual([{ Activate: roll }])
    expect(plays[0]?.label).toBe(`{T}: ${words}`)
    expect(activationNotes(found).get(10)?.usable).toEqual([abilityKey(roll)])
  })

  it('collects the abilities of one card in the order the offer lists them, and of several cards apart', () => {
    const objects = table(
      placed(10, 'Battlefield', ME),
      placed(11, { Graveyard: ME }, ME),
      placed(12, 'Battlefield', THEM),
    )
    const found = abilityPlays(options([ref(11), ref(10, 2), ref(12), ref(10, 1)]), objects, ME)
    expect([...found.keys()]).toEqual([11, 10])
    expect(found.get(10)?.map((play) => play.action)).toEqual([
      { Activate: ref(10, 2) },
      { Activate: ref(10, 1) },
    ])
  })

  it('tells abilities of one index apart by where they come from', () => {
    const printed = ref(10, 0)
    const granted: AbilityRef = { object: 10, ability: 0, source: { PrintedKeyword: 3 } }
    const objects = table(
      placed(10, 'Battlefield', ME, [
        worded(printed, { cost: '{T}', effect: 'Scry 1.' }),
        worded(granted, { cost: '', effect: 'Equip {1}', keyword: 'Equip {1}', unworded: true }),
      ]),
    )
    const plays = abilityPlays(options([granted, printed]), objects, ME).get(10)
    expect(plays?.map((play) => play.label)).toEqual(['Equip {1}', '{T}: Scry 1.'])
    expect(new Set(plays?.map((play) => play.key)).size).toBe(2)
  })
})

describe('how an ability is worded', () => {
  const lineOf = (activated: ActivatedView | undefined, of = ref(10, 1)) => {
    const objects = table(placed(10, 'Battlefield', ME, activated === undefined ? undefined : [activated]))
    return abilityPlays(options([of]), objects, ME).get(10)?.[0]
  }

  it.each<[string, ActivatedView | undefined, string, string | undefined, string]>([
    [
      'cost and effect',
      worded(ref(10, 1)),
      '{2}, {T}: Draw a card.',
      undefined,
      'Activate 2, tap: Draw a card.',
    ],
    [
      'an effect with no cost',
      worded(ref(10, 1), { cost: '' }),
      'Draw a card.',
      undefined,
      'Activate Draw a card.',
    ],
    [
      'a loyalty cost',
      worded(ref(10, 1), { cost: '+1', effect: 'Scry 2.' }),
      '+1: Scry 2.',
      undefined,
      'Activate +1: Scry 2.',
    ],
    [
      'a keyword, with the effect under it',
      worded(ref(10, 1), {
        cost: '{1}',
        effect: 'Attach to target creature you control.',
        keyword: 'Equip {1}',
      }),
      'Equip {1}',
      '{1}: Attach to target creature you control.',
      'Activate Equip 1',
    ],
    [
      'an ability the writer cannot word',
      worded(ref(10, 1), { cost: '', effect: 'Use its ability.', unworded: true }),
      'Use its ability.',
      undefined,
      'Activate Use its ability.',
    ],
    [
      'no words at all',
      undefined,
      'Use an ability of this card',
      undefined,
      'Activate an ability of this card',
    ],
  ])('%s', (_name, activated, label, detail, words) => {
    const play = lineOf(activated)
    expect(play?.label).toBe(label)
    expect(play?.detail).toBe(detail)
    expect(play?.words).toBe(words)
  })

  it.each([
    ['{2}, {T}', '2, tap'],
    ['{W}{U}', 'white blue'],
    ['{3}{B}{B}', '3 black black'],
    ['{W/P}', 'white or life'],
    ['{R/G}: Add {C}.', 'red or green: Add colorless.'],
    ['Sacrifice Treasure', 'Sacrifice Treasure'],
  ])('reads %s aloud as %s', (text, aloud) => {
    expect(spoken(text)).toBe(aloud)
  })
})

describe('the plays of a card', () => {
  const objects = table(
    placed(10, 'Battlefield', ME, [worded(ref(10, 1)), worded(ref(10, 2), { cost: '', effect: 'Scry 1.' })]),
  )
  const found = abilityPlays(options([ref(10, 1), ref(10, 2)]), objects, ME)
  const tap = (ability: number, produces: 'Green' | 'Red' = 'Green') => ({
    source: { object: 10, ability },
    produces,
  })

  it('lists a spell first, then the abilities, then the mana', () => {
    const plays = playsOf(10, 'Gem', options([], { castable: [10] }), found, [tap(0, 'Red')])
    expect(plays.map((play) => play.action)).toEqual([
      { CastSpell: 10 },
      { Activate: ref(10, 1) },
      { Activate: ref(10, 2) },
      { ActivateMana: { object: 10, ability: 0 } },
    ])
    expect(plays.map((play) => play.words).at(0)).toBe('Cast Gem')
    expect(plays.map((play) => play.words).at(-1)).toBe('Add red mana')
  })

  it('plays a land and does not cast the card offered as both', () => {
    const plays = playsOf(10, 'Gem', options([], { playable_lands: [10], castable: [10] }), found, [])
    expect(plays.map((play) => play.action).at(0)).toEqual({ PlayLand: 10 })
    expect(plays).toHaveLength(3)
  })

  it('tells two mana abilities of one colour apart by their place on the card', () => {
    const plays = playsOf(10, 'Gem', options([]), found, [tap(0), tap(3)])
    expect(plays.slice(2).map((play) => play.words)).toEqual([
      'Add green (ability 1) mana',
      'Add green (ability 4) mana',
    ])
  })

  it('has the abilities alone for a graveyard card', () => {
    expect(playsOf(10, 'Gem', options([]), found, []).map((play) => play.key)).toHaveLength(2)
  })

  it.each<[string, boolean, string[]]>([
    ['a Spirit Guide in the hand', true, ['Cast Guide', 'Add red mana, exiling it']],
    ['a permanent', false, ['Cast Guide', 'Add red mana']],
  ])('offers the cast and the mana of %s', (_name, exile, words) => {
    const plays = playsOf(10, 'Guide', options([], { castable: [10] }), new Map(), [
      { ...tap(0, 'Red'), exile },
    ])
    expect(plays.map((play) => play.words)).toEqual(words)
  })
})

describe('what a screen reader hears', () => {
  const objects = table(
    placed(10, 'Battlefield', ME, [
      worded(ref(10, 0), { cost: '{T}', effect: 'Scry 1.' }),
      worded(ref(10, 1)),
    ]),
    placed(11, 'Battlefield', ME, [worded(ref(11, 0), { cost: '{T}', effect: 'Scry 1.' })]),
  )
  const found = abilityPlays(options([ref(10, 0), ref(10, 1), ref(11, 0)]), objects, ME)

  it('names the one ability, or how many a card has', () => {
    expect(activateWords(found.get(11) ?? [])).toBe('Activate tap: Scry 1.')
    expect(activateWords(found.get(10) ?? [])).toBe('Activate one of 2 abilities')
  })

  it('gives every offered card a note and no other card', () => {
    const notes = activationNotes(found)
    expect([...notes.keys()].sort()).toEqual([10, 11])
    expect(notes.get(11)).toEqual({
      words: 'Activate tap: Scry 1.',
      usable: [abilityKey(ref(11, 0))],
    })
    expect(notes.get(10)?.usable).toEqual([abilityKey(ref(10, 0)), abilityKey(ref(10, 1))])
  })
})

describe('a hand card with an ability', () => {
  const cycling = worded(ref(10, 0), {
    cost: '',
    effect: 'Cycling {2}',
    keyword: 'Cycling {2}',
    unworded: true,
  })
  const objects = table(placed(10, { Hand: ME }, ME, [cycling]))
  const found = abilityPlays(options([ref(10, 0)]), objects, ME)

  it('lists its cast first and its cycling second', () => {
    const plays = playsOf(10, 'Cycler', options([ref(10, 0)], { castable: [10] }), found, [])
    expect(plays.map((play) => play.label)).toEqual(['Cast Cycler', 'Cycling {2}'])
    expect(plays.map((play) => play.action)).toEqual([{ CastSpell: 10 }, { Activate: ref(10, 0) }])
  })

  it('offers its cycling alone while it cannot be cast', () => {
    const plays = playsOf(10, 'Cycler', options([ref(10, 0)]), found, [])
    expect(plays.map((play) => play.words)).toEqual(['Activate Cycling 2'])
  })
})

describe('a hand card that can be cast or typecycled names each play with its cost and effect', () => {
  const plainscycling = worded(ref(10, 1), {
    cost: '{2}, Discard this card',
    effect: 'Search your library for a Plains card, reveal it, put it into your hand, then shuffle.',
    keyword: 'Plainscycling {2}',
  })
  const angel = placed(10, { Hand: ME }, ME, [plainscycling], {
    name: 'Angel of the Ruins',
    mana_cost: [{ Generic: 5 }, { Colored: 'White' }, { Colored: 'White' }],
    types: ['Artifact', 'Creature'],
    subtypes: ['Angel'],
    power: 5,
    toughness: 7,
  })
  const found = abilityPlays(options([ref(10, 1)]), table(angel), ME)

  it('lists the cast with its mana cost and what it is, then the typecycling with its cost and effect', () => {
    const plays = playsOf(10, angel.name, options([ref(10, 1)], { castable: [10] }), found, [], angel)
    expect(plays.map((play) => [play.label, play.detail])).toEqual([
      ['Cast Angel of the Ruins', '{5}{W}{W} · Artifact Creature — Angel 5/7'],
      [
        'Plainscycling {2}',
        '{2}, Discard this card: Search your library for a Plains card, reveal it, put it into your hand, then shuffle.',
      ],
    ])
  })

  it.each([
    [
      'a creature',
      card({ mana_cost: [{ Generic: 1 }, { Colored: 'Green' }] }),
      '{1}{G} · Creature — Bear 2/2',
    ],
    [
      'a sorcery',
      card({
        mana_cost: [{ Colored: 'Red' }],
        types: ['Sorcery'],
        subtypes: [],
        power: null,
        toughness: null,
      }),
      '{R} · Sorcery',
    ],
    [
      'a card with no mana cost',
      card({ mana_cost: null, types: ['Instant'], subtypes: [], power: null, toughness: null }),
      'Instant',
    ],
    ['a cost reduced now', card({ cost_now: [{ Colored: 'Green' }] }), '{G} · Creature — Bear 2/2'],
  ])('words the cast of %s', (_what, object, expected) => {
    expect(castDetail(object)).toBe(expected)
  })

  it.each([
    ['Plainscycling {2}', 'Plainscycling'],
    ['Basic landcycling {1}', 'Basic landcycling'],
    ['Equip {1}', 'Equip'],
    ['Crew 3', 'Crew'],
    ['Cycling {2}', 'Cycling'],
    [undefined, undefined],
  ])('calls the activation of the keyword line %s by its keyword', (keyword, expected) => {
    const object = placed(10, { Hand: ME }, ME, [
      worded(ref(10, 0), keyword === undefined ? {} : { keyword }),
    ])
    expect(keywordDoing(ref(10, 0), object)).toBe(expected)
  })
})

describe('the notes laid over the hand reasons', () => {
  const reason: CardNote = { hint: 'Needs mana', line: 'Not enough mana', words: 'needs mana' }
  const doing: CardNote = { words: 'Activate Cycling 2', usable: ['k'] }
  const cases: [string, CardNotes, CardNotes, CardNotes][] = [
    [
      'no activation leaves the hand notes as they are',
      new Map([[1, reason]]),
      new Map(),
      new Map([[1, reason]]),
    ],
    [
      'an activation alone is the note of the card',
      new Map([[2, reason]]),
      new Map([[1, doing]]),
      new Map([
        [1, doing],
        [2, reason],
      ]),
    ],
    [
      'a card that cannot be cast keeps no hint, and its words and preview line say why',
      new Map([[1, reason]]),
      new Map([[1, doing]]),
      new Map([
        [
          1,
          {
            words: 'Activate Cycling 2, not castable: needs mana',
            line: 'Not castable: not enough mana',
            usable: ['k'],
          },
        ],
      ]),
    ],
    [
      'a reason with no preview line adds none',
      new Map([[1, { hint: 'Not now', words: 'not now' }]]),
      new Map([[1, doing]]),
      new Map([[1, { words: 'Activate Cycling 2, not castable: not now', usable: ['k'] }]]),
    ],
  ]
  it.each(cases)('%s', (_name, hand, activation, expected) => {
    expect(mergeNotes(hand, activation)).toEqual(expected)
  })
})

describe('special actions are offered as plays', () => {
  const cases: [string, Partial<PriorityOptions>, Zone, PriorityAction][] = [
    ['suspend', { suspendable: [10] }, { Hand: ME }, { Suspend: 10 }],
    ['foretell', { foretellable: [10] }, { Hand: ME }, { Foretell: 10 }],
    ['plot', { plottable: [10] }, { Hand: ME }, { Plot: 10 }],
    ['plot from the top of the library', { plottable: [10] }, { Library: ME }, { Plot: 10 }],
    ['discard any time (Circling Vultures)', { r120_discardable: [10] }, { Hand: ME }, { R120Discard: 10 }],
    ['turn face up', { turnable: [10] }, 'Battlefield', { TurnFaceUp: 10 }],
    [
      'cast prepared',
      { faces: [{ card: 10, face: 1, name: 'Spell', land: false, prepared: true }] },
      'Battlefield',
      { CastPrepared: 10 },
    ],
  ]
  it.each(cases)('%s', (_name, over, zone, action) => {
    const found = abilityPlays(options([], over), table(placed(10, zone, ME)), ME)
    expect(found.get(10)?.map((play) => play.action)).toEqual([action])
    expect(activationNotes(found).get(10)?.usable).toHaveLength(1)
  })

  it.each([
    ['an adventure or a split card in hand', { Hand: ME }, 0],
    ['a card castable from a graveyard', { Graveyard: ME }, 0],
  ] as const)('asks the face of %s with the cast, not as a prepared spell', (_name, zone, plays) => {
    const over = { castable: [10], faces: [{ card: 10, face: 1, name: 'Stomp', land: false }] }
    expect(abilityPlays(options([], over), table(placed(10, zone, ME)), ME).get(10) ?? []).toHaveLength(plays)
  })

  it('leaves out an opponent card and a spectator seat', () => {
    const over = { turnable: [10] }
    expect(abilityPlays(options([], over), table(placed(10, 'Battlefield', THEM)), ME).size).toBe(0)
    expect(abilityPlays(options([], over), table(placed(10, 'Battlefield', ME)), null).size).toBe(0)
  })
})

describe('a source whose effect the viewer may pay to ignore is a play on it, whoever controls it', () => {
  const ignoring: Partial<PriorityOptions> = { ignorable: [{ object: 10, cost: [{ Generic: 2 }] }] }

  it.each([
    ['their own', ME],
    ['an opponent', THEM],
  ])('is worded with its price on a permanent of %s', (_name, controller) => {
    const found = abilityPlays(options([], ignoring), table(placed(10, 'Battlefield', controller)), ME)
    expect(found.get(10)?.map((play) => [play.label, play.action])).toEqual([
      ['Pay {2}: ignore its effect this turn', { IgnoreEffect: 10 }],
    ])
  })

  it('is worded with the words of a price that takes more than mana', () => {
    const words: Partial<PriorityOptions> = {
      ignorable: [{ object: 10, cost: [], words: 'Exile three cards from your graveyard' }],
    }
    const found = abilityPlays(options([], words), table(placed(10, 'Battlefield', ME)), ME)
    expect(found.get(10)?.map((play) => play.label)).toEqual([
      'Exile three cards from your graveyard: ignore its effect this turn',
    ])
  })

  it('is not offered to a spectator seat', () => {
    expect(abilityPlays(options([], ignoring), table(placed(10, 'Battlefield', ME)), null).size).toBe(0)
  })
})

describe('an effect the viewer may end by paying is a play on the permanent it changes', () => {
  const ending: Partial<PriorityOptions> = {
    endable: [{ effect: 7, object: 10, cost: [{ Colored: 'White' }] }],
  }

  it('is worded with its price and answers with the effect', () => {
    const found = abilityPlays(options([], ending), table(placed(10, 'Battlefield', ME)), ME)
    expect(found.get(10)?.map((play) => [play.label, play.action])).toEqual([
      ['Pay {W}: end the effect', { EndEffect: 7 }],
    ])
  })

  it.each([
    ['a permanent that left the battlefield', placed(10, { Graveyard: ME }, ME), ME],
    ['a spectator seat', placed(10, 'Battlefield', ME), null],
  ])('is not offered for %s', (_name, object, seat) => {
    expect(abilityPlays(options([], ending), table(object), seat).size).toBe(0)
  })
})

describe('a rule the viewer may pay to do is a play on the card whose spell began it', () => {
  const paying: Partial<PriorityOptions> = {
    r114_payable: [{ effect: 9, object: 10, cost: [{ Generic: 1 }] }],
  }

  it.each([
    ['in the graveyard', placed(10, { Graveyard: ME }, ME)],
    ['on the battlefield', placed(10, 'Battlefield', ME)],
  ])('is worded with its price and answers with the rule effect %s', (_name, object) => {
    const found = abilityPlays(options([], paying), table(object), ME)
    expect(found.get(10)?.map((play) => play.action)).toEqual([{ R114PayToDo: 9 }])
    expect(found.get(10)?.[0]?.label).toMatch(/^Pay \{1\}: /)
  })

  it('is not offered to a spectator seat', () => {
    expect(abilityPlays(options([], paying), table(placed(10, { Graveyard: ME }, ME)), null).size).toBe(0)
  })
})

describe('a play whose line says only a name', () => {
  const play = (cue: string): Play => ({
    key: cue,
    label: `${cue} Bolt`,
    words: cue,
    cue,
    action: { Suspend: 1 },
  })
  it.each([
    [
      'Foretell',
      'Flash\nForetell {4}{R}{R} (During your turn...)',
      'Foretell {2}',
      'Cast it later for {4}{R}{R}.',
    ],
    ['Foretell', '', 'Foretell {2}', 'Cast it later for less.'],
    ['Suspend', '', 'Suspend', 'Cast it free in some turns.'],
    ['Suspend', 'Suspend 2\u2014{G} (Rather than...)', 'Suspend {G}', 'Cast it free in 2 turns.'],
    ['Plot', 'Plot {1}{R} (You may pay...)', 'Plot {1}{R}', 'Cast it free on a later turn.'],
    ['Station', '', 'Station', 'Tap another creature: add counters equal to its power.'],
  ])('%s says its cost and what it does', (cue, text, label, detail) => {
    expect(toldPlay(play(cue), text)).toMatchObject({ label, detail })
  })

  it.each([
    ['Activate', null],
    ['Discard', 'Suspend 2\u2014{G}'],
    ['constructor', ''],
  ])('%s stays as it is without the words for it', (cue, text) => {
    expect(toldPlay(play(cue), text)).toEqual(play(cue))
  })
})

describe('the two sides of a card and what it cannot do now', () => {
  const MIRE = { card: 10, face: 1, name: 'Malakir Mire', land: true }
  const FRONT = { card: 10, face: 0, name: 'Malakir Rebirth', land: true }
  const rebirth = card({ id: 10, name: 'Malakir Rebirth', zone: { Hand: ME }, types: ['Instant'] })
  const byId = { 10: rebirth }
  const short: PriorityOptions['unplayable'] = [
    { card: 10, reason: 'Mana', why: { Mana: { cost: [{ Colored: 'Black' }], at_hand: 0 } } },
  ]
  it.each<[string, Partial<PriorityOptions>, string[], string[]]>([
    ['the land side alone', { faces: [MIRE], unplayable: short }, ['land-1'], ['cast']],
    ['both sides', { faces: [MIRE], castable: [10] }, ['cast', 'land-1'], []],
    ['two land sides', { faces: [FRONT, MIRE], playable_lands: [10] }, ['land', 'land-1'], []],
    [
      'a side to cast is asked by the cast',
      { faces: [{ ...MIRE, land: false }], castable: [10] },
      ['cast'],
      [],
    ],
    ['nothing', { unplayable: short }, [], ['cast']],
  ])('%s', (_what, over, plays, blocked) => {
    const offer = options([], over)
    const found = abilityPlays(offer, byId, ME)
    expect(playsOf(10, rebirth.name, offer, found, []).map((play) => play.key)).toEqual(plays)
    expect(blockedPlays(10, offer, byId).map((line) => line.key)).toEqual(blocked)
  })

  it('names the side and answers with its place', () => {
    const [play] = abilityPlays(options([], { faces: [MIRE] }), byId, ME).get(10) ?? []
    expect(play).toMatchObject({ label: 'Play Malakir Mire', action: { PlayLandFace: [10, 1] } })
  })
})
