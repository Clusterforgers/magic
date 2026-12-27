// Goal: every manual action reads as one log sentence ending "(by hand)", a moved card names the zone it left, the events that carry the change are not told twice, what follows them (deaths, triggers) stays, and a viewer who cannot see the card gets the same sentence without its name.
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { Event, EventView, ManualAction, PlayerId } from '@/protocol/generated'
import { hid, pub } from '@/test-utils/turnEvents'
import { describeEvent } from '../eventText'
import { foldLog } from '../logFold'

const NAMES = ['Ana', 'Bo']
const CARDS: Record<number, string> = {
  1: 'Sol Ring',
  2: 'Grizzly Bears',
  3: 'Sword',
  4: 'Forest',
  5: 'Llanowar Elves',
  6: 'Island',
  7: 'Mountain',
}
const names = {
  seat: (seat: PlayerId) => NAMES[seat] ?? `Seat ${seat}`,
  card: (id: number) => CARDS[id] ?? 'a card',
}

const action = (what: ManualAction, player: PlayerId = 1): EventView =>
  pub({ ManualAction: { player, action: what } })
const log = (events: readonly EventView[]): LogEntry[] => events.map((event, seq) => ({ seq, event }))
const fold = (events: readonly EventView[]): string[] =>
  foldLog(log(events), names, { seats: [0, 1] }).map((line) => line.text)

describe('the sentence of each manual action', () => {
  const sentences: [string, ManualAction, string][] = [
    ['a move', { Move: { object: 1, to: 'Graveyard' } }, 'Bo moves Sol Ring to the graveyard (by hand)'],
    ['a move to the hand', { Move: { object: 1, to: 'Hand' } }, 'Bo moves Sol Ring to the hand (by hand)'],
    ['a move to exile', { Move: { object: 1, to: 'Exile' } }, 'Bo moves Sol Ring to exile (by hand)'],
    [
      'a move to the battlefield',
      { Move: { object: 1, to: 'Battlefield' } },
      'Bo moves Sol Ring to the battlefield (by hand)',
    ],
    [
      'a move to the top of the library',
      { Move: { object: 1, to: 'LibraryTop' } },
      'Bo moves Sol Ring to the top of the library (by hand)',
    ],
    [
      'a move to the bottom of the library',
      { Move: { object: 1, to: 'LibraryBottom' } },
      'Bo moves Sol Ring to the bottom of the library (by hand)',
    ],
    [
      'a move to the command zone',
      { Move: { object: 1, to: 'Command' } },
      'Bo moves Sol Ring to the command zone (by hand)',
    ],
    [
      'the top cards moved',
      { MoveTop: { count: 3, to: 'Graveyard' } },
      'Bo moves the top 3 cards of their library to the graveyard (by hand)',
    ],
    [
      'the top card moved',
      { MoveTop: { count: 1, to: 'Hand' } },
      'Bo moves the top 1 card of their library to the hand (by hand)',
    ],
    [
      'a counter put on',
      { Counters: { object: 2, counter: '+1/+1', delta: 1 } },
      'Bo puts a +1/+1 counter on Grizzly Bears (by hand)',
    ],
    [
      'counters taken off',
      { Counters: { object: 2, counter: { Other: 'oil' }, delta: -3 } },
      'Bo removes 3 oil counters from Grizzly Bears (by hand)',
    ],
    [
      'player counters gained',
      { PlayerCounters: { player: 1, counter: 'poison', delta: 2 } },
      'Bo gets 2 poison counters (by hand)',
    ],
    [
      'player counters lost',
      { PlayerCounters: { player: 1, counter: 'poison', delta: -1 } },
      'Bo loses a poison counter (by hand)',
    ],
    ['life gained', { Life: { player: 1, delta: 5 } }, 'Bo gains 5 life (by hand)'],
    ['life lost', { Life: { player: 1, delta: -3 } }, 'Bo loses 3 life (by hand)'],
    [
      'a common token',
      { CreateToken: { token: { Common: 'Treasure' }, count: 2 } },
      'Bo creates 2 Treasure tokens (by hand)',
    ],
    [
      'a custom token',
      {
        CreateToken: {
          token: {
            Custom: { name: 'Knight', colors: [], types: ['Creature'], subtypes: [], power: 2, toughness: 2 },
          },
          count: 1,
        },
      },
      'Bo creates 1 Knight token (by hand)',
    ],
    [
      'a token of a card',
      { CreateToken: { token: { Card: { card: 'Abstruse Interference', index: 0 } }, count: 2 } },
      'Bo creates 2 tokens Abstruse Interference makes (by hand)',
    ],
    [
      'a token copy',
      { CopyToken: { object: 4, count: 2 } },
      'Bo creates 2 tokens that are copies of Forest (by hand)',
    ],
    ['a tap', { Tap: { object: 4 } }, 'Bo taps Forest (by hand)'],
    ['an untap', { Untap: { object: 4 } }, 'Bo untaps Forest (by hand)'],
    ['a draw', { Draw: { count: 2 } }, 'Bo draws 2 cards (by hand)'],
    ['a discard', { Discard: { object: 1 } }, 'Bo discards Sol Ring (by hand)'],
    ['an attach', { Attach: { object: 3, to: 2 } }, 'Bo attaches Sword to Grizzly Bears (by hand)'],
    ['an unattach', { Unattach: { object: 3 } }, 'Bo takes Sword off what it is attached to (by hand)'],
    [
      'damage to a player',
      { Damage: { source: 1, target: { Player: 0 }, amount: 2 } },
      'Bo: Sol Ring deals 2 damage to Ana (by hand)',
    ],
    [
      'damage to a creature',
      { Damage: { source: 1, target: { Object: 2 }, amount: 3 } },
      'Bo: Sol Ring deals 3 damage to Grizzly Bears (by hand)',
    ],
    ['mana added', { AddMana: { mana: 'Green', count: 2 } }, 'Bo adds {G}{G} (by hand)'],
    ['colorless mana added', { AddMana: { mana: 'Colorless', count: 1 } }, 'Bo adds {C} (by hand)'],
    [
      'a pump',
      { Pump: { object: 2, power: 2, toughness: 0 } },
      'Bo gives Grizzly Bears +2/+0 until end of turn (by hand)',
    ],
    [
      'a shrink',
      { Pump: { object: 2, power: -1, toughness: -3 } },
      'Bo gives Grizzly Bears -1/-3 until end of turn (by hand)',
    ],
    [
      'a look at the top',
      { LookTop: { count: 3 } },
      'Bo looks at the top 3 cards of their library (by hand)',
    ],
    [
      'the top put back',
      { ArrangeTop: { top: [5], bottom: [6, 7], graveyard: [] } },
      'Bo puts back the top 3 cards of their library: Llanowar Elves on top, Island and Mountain on the bottom (by hand)',
    ],
    [
      'the top milled and kept',
      { ArrangeTop: { top: [5], bottom: [], graveyard: [6] } },
      'Bo puts back the top 2 cards of their library: Llanowar Elves on top, Island into their graveyard (by hand)',
    ],
    ['a shuffle', { Shuffle: {} }, 'Bo shuffles their library (by hand)'],
    [
      'a hand card revealed',
      { Reveal: { what: { Hand: { object: 4 } } } },
      'Bo reveals Forest from their hand (by hand)',
    ],
    [
      'the top card revealed',
      { Reveal: { what: { Top: {} } } },
      'Bo reveals the top card of their library (by hand)',
    ],
    [
      'a note',
      { Note: { object: 2, text: '  has haste ' } },
      'Bo puts a note on Grizzly Bears: “has haste” (by hand)',
    ],
    [
      'a keyword until end of turn',
      { GrantAbility: { object: 2, grant: { Keyword: 'FirstStrike' }, until_end_of_turn: true } },
      'Bo gives Grizzly Bears First strike until end of turn (by hand)',
    ],
    [
      'a line of text for good',
      { GrantAbility: { object: 2, grant: { Text: ' has haste ' }, until_end_of_turn: false } },
      'Bo gives Grizzly Bears “has haste” for good (by hand)',
    ],
    ['a note cleared', { Note: { object: 2, text: ' ' } }, 'Bo clears the note on Grizzly Bears (by hand)'],
    ['a search', { Search: {} }, 'Bo searches their library (by hand)'],
    [
      'a tutor',
      { Tutor: { object: 1 } },
      'Bo puts Sol Ring from their library into their hand and shuffles (by hand)',
    ],
    [
      'a sickness removed',
      { RemoveSickness: { object: 2 } },
      'Bo removes summoning sickness from Grizzly Bears (by hand)',
    ],
    ['a sacrifice', { Sacrifice: { object: 2 } }, 'Bo sacrifices Grizzly Bears (by hand)'],
    [
      'control given',
      { GiveControl: { object: 2, to: 0 } },
      'Bo gives control of Grizzly Bears to Ana (by hand)',
    ],
  ]
  it.each(sentences)('%s', (_name, what, text) => {
    const line = describeEvent(action(what), names)
    expect(line).toEqual({ text, minor: false })
    expect(fold([action(what)])).toEqual([text])
  })

  it('names the seat that acted', () => {
    expect(describeEvent(action({ Tap: { object: 4 } }, 0), names).text).toBe('Ana taps Forest (by hand)')
  })

  it('tells a move the viewer cannot name without the name', () => {
    const line = describeEvent(hid({ ManualMove: { player: 1, to: 'LibraryTop' } }), names)
    expect(line.text).toBe('Bo moves a card to the top of the library (by hand)')
  })

  it('tells the top cards another seat put back by their counts', () => {
    const line = describeEvent(hid({ ManualArrange: { player: 1, top: 2, bottom: 0, graveyard: 1 } }), names)
    expect(line.text).toBe(
      'Bo puts back the top 3 cards of their library: 2 on top, 1 into their graveyard (by hand)',
    )
  })
})

describe('a look at the top, a put-back and a reveal name the cards to the seat that knows them', () => {
  const looked = pub({ LibraryLooked: { player: 1, cards: [5, 6, 7] } })
  const seenByOthers = hid({ LibraryLooked: { player: 1, count: 3 } })

  it('names the cards of a look for the seat that looked, and counts them for the others', () => {
    const own = [action({ LookTop: { count: 3 } }), looked]
    expect(fold(own)).toEqual([
      'Bo looks at the top 3 cards of their library: Llanowar Elves, Island and Mountain (by hand)',
    ])
    const others = [action({ LookTop: { count: 3 } }), seenByOthers]
    expect(fold(others)).toEqual(['Bo looks at the top 3 cards of their library (by hand)'])
  })

  it('names the top card of a reveal from the event that follows it', () => {
    const shown = pub({ Revealed: { player: 1, cards: [5] } })
    expect(fold([action({ Reveal: { what: { Top: {} } } }), shown])).toEqual([
      'Bo reveals the top card of their library: Llanowar Elves (by hand)',
    ])
  })

  it('keeps the names of the cards a look told after the view has forgotten them', () => {
    const entries: LogEntry[] = [
      { seq: 0, event: action({ LookTop: { count: 2 } }) },
      {
        seq: 1,
        event: pub({ LibraryLooked: { player: 1, cards: [5, 6] } }),
        names: { 5: 'Llanowar Elves', 6: 'Island' },
      },
    ]
    const forgot = { seat: names.seat, card: () => 'a card' }
    const told = (log: LogEntry[]): string[] =>
      foldLog(log, forgot, { seats: [0, 1] }).map((line) => line.text)
    expect(told(entries)).toEqual([
      'Bo looks at the top 2 cards of their library: Llanowar Elves and Island (by hand)',
    ])
    expect(told(entries.map(({ names: _kept, ...entry }) => entry))).toEqual([
      'Bo looks at the top 2 cards of their library: a card and a card (by hand)',
    ])
  })

  it('tells a shuffle, a put-back and a reveal in the log of the other seats without the cards', () => {
    expect(fold([action({ Shuffle: {} }), hid({ LibraryShuffled: { player: 1 } })])).toEqual([
      'Bo shuffles their library (by hand)',
    ])
  })
})

describe('a move names the zone the card left', () => {
  const left = (from: Event extends infer E ? (E extends { ZoneChanged: infer Z } ? Z : never) : never) =>
    pub({ ZoneChanged: from })

  it.each([
    ['the battlefield', 'Battlefield', 'Graveyard', 'the battlefield'],
    ['the hand', { Hand: 1 }, 'Graveyard', 'the hand'],
    ['the graveyard', { Graveyard: 1 }, 'Exile', 'the graveyard'],
    ['exile', 'Exile', 'Hand', 'exile'],
    ['the command zone', { Command: 1 }, 'Battlefield', 'the command zone'],
  ] as const)('from %s', (_name, from, to, words) => {
    const zones = {
      Graveyard: { Graveyard: 1 },
      Exile: 'Exile',
      Hand: { Hand: 1 },
      Battlefield: 'Battlefield',
    } as const
    const lines = fold([
      action({ Move: { object: 1, to } }),
      left({ object: 1, from, to: zones[to], cause: 'Moved' }),
    ])
    expect(lines).toHaveLength(1)
    expect(lines[0]).toMatch(new RegExp(`^Bo moves Sol Ring from ${words} to `))
    expect(lines[0]).toMatch(/\(by hand\)$/)
  })

  it('tells the example of the roadmap in full', () => {
    expect(
      fold([
        action({ Move: { object: 1, to: 'Graveyard' } }),
        left({ object: 1, from: 'Battlefield', to: { Graveyard: 1 }, cause: 'Moved' }),
      ]),
    ).toEqual(['Bo moves Sol Ring from the battlefield to the graveyard (by hand)'])
  })
})

describe('an action on what another seat owns names the seat and the owner', () => {
  const owned = { ...names, owner: (id: number) => (id === 1 ? 0 : id === 2 ? 1 : undefined) }
  const told = (what: ManualAction, player: PlayerId = 1): string =>
    describeEvent(action(what, player), owned).text

  it.each<[string, ManualAction, PlayerId, string]>([
    [
      'a move of a card of another seat',
      { Move: { object: 1, to: 'Graveyard' } },
      1,
      "Bo moves Ana's Sol Ring to the graveyard (by hand)",
    ],
    [
      'a counter on a card of another seat',
      { Counters: { object: 1, counter: '+1/+1', delta: 1 } },
      1,
      "Bo puts a +1/+1 counter on Ana's Sol Ring (by hand)",
    ],
    ['a tap of a card of another seat', { Tap: { object: 1 } }, 1, "Bo taps Ana's Sol Ring (by hand)"],
    [
      'damage from a card of another seat to a card of the seat',
      { Damage: { source: 1, target: { Object: 2 }, amount: 2 } },
      1,
      "Bo: Ana's Sol Ring deals 2 damage to Grizzly Bears (by hand)",
    ],
    [
      'control taken of a card of another seat',
      { GiveControl: { object: 1, to: 1 } },
      1,
      "Bo takes control of Ana's Sol Ring (by hand)",
    ],
    [
      'life lost by another seat',
      { Life: { player: 0, delta: -3 } },
      1,
      'Bo makes Ana lose 3 life (by hand)',
    ],
    [
      'life gained by another seat',
      { Life: { player: 0, delta: 4 } },
      1,
      'Bo makes Ana gain 4 life (by hand)',
    ],
    [
      'counters put on another seat',
      { PlayerCounters: { player: 0, counter: 'poison', delta: 2 } },
      1,
      'Bo puts 2 poison counters on Ana (by hand)',
    ],
    [
      'counters taken off another seat',
      { PlayerCounters: { player: 0, counter: 'poison', delta: -1 } },
      1,
      'Bo removes a poison counter from Ana (by hand)',
    ],
    [
      'the top cards of another library',
      { MoveTop: { count: 2, to: 'Graveyard', library: 0 } },
      1,
      "Bo moves the top 2 cards of Ana's library to the graveyard (by hand)",
    ],
    [
      'the top cards of the seat’s own library, named',
      { MoveTop: { count: 2, to: 'Graveyard', library: 1 } },
      1,
      'Bo moves the top 2 cards of their library to the graveyard (by hand)',
    ],
  ])('%s', (_name, what, player, text) => {
    expect(told(what, player)).toBe(text)
  })

  it('leaves the owner out for a card of the seat itself and for a card whose owner is not known', () => {
    expect(told({ Move: { object: 2, to: 'Graveyard' } })).toBe(
      'Bo moves Grizzly Bears to the graveyard (by hand)',
    )
    expect(told({ Move: { object: 3, to: 'Graveyard' } })).toBe('Bo moves Sword to the graveyard (by hand)')
  })

  it('names the owner of a token that is gone from the owners the entry remembered', () => {
    const entry = (event: EventView, owners?: Record<number, PlayerId>): LogEntry => ({
      seq: 0,
      event,
      ...(owners === undefined ? {} : { owners }),
    })
    const lines = foldLog([entry(action({ Move: { object: 3, to: 'Graveyard' } }), { 3: 0 })], names, {
      seats: [0, 1],
    }).map((line) => line.text)
    expect(lines).toEqual(["Bo moves Ana's Sword to the graveyard (by hand)"])
  })
})

describe('the events of the change', () => {
  const zone = (
    object: number,
    from: 'Battlefield' | { Hand: number },
    to: 'Exile' | { Graveyard: number },
  ) => pub({ ZoneChanged: { object, from, to, cause: 'Moved' } })

  it('are told once, in the sentence, and the log goes on after them', () => {
    const events = [
      pub({ LifeLost: { player: 0, amount: 1 } }),
      action({ Counters: { object: 2, counter: '+1/+1', delta: 1 } }),
      pub({ CountersChanged: { on: { Object: { id: 2, counter: 0 } }, counter: '+1/+1', delta: 1 } }),
      pub({ LifeGained: { player: 0, amount: 2 } }),
    ]
    expect(fold(events)).toEqual([
      'Ana loses 1 life',
      'Bo puts a +1/+1 counter on Grizzly Bears (by hand)',
      'Ana gains 2 life',
    ])
  })

  it('leave in what a change set off, such as the life a creature put into the graveyard costs', () => {
    const events = [
      action({ Move: { object: 2, to: 'Graveyard' } }),
      zone(2, 'Battlefield', { Graveyard: 1 }),
      pub({ LifeLost: { player: 0, amount: 1 } }),
    ]
    expect(fold(events)).toEqual([
      'Bo moves Grizzly Bears from the battlefield to the graveyard (by hand)',
      'Ana loses 1 life',
    ])
  })

  it.each([
    [
      'a draw',
      { Draw: { count: 2 } },
      [pub({ CardDrawn: { player: 1, object: 1 } }), pub({ CardDrawn: { player: 1, object: 2 } })],
    ],
    [
      'the top cards moved',
      { MoveTop: { count: 2, to: 'Graveyard' } },
      [zone(1, { Hand: 1 }, { Graveyard: 1 }), zone(2, { Hand: 1 }, { Graveyard: 1 })],
    ],
    ['a tap', { Tap: { object: 4 } }, [pub({ PermanentTapped: { object: 4 } })]],
    ['an untap', { Untap: { object: 4 } }, [pub({ PermanentUntapped: { object: 4 } })]],
    ['life gained', { Life: { player: 1, delta: 2 } }, [pub({ LifeGained: { player: 1, amount: 2 } })]],
    ['life lost', { Life: { player: 1, delta: -2 } }, [pub({ LifeLost: { player: 1, amount: 2 } })]],
    ['an attach', { Attach: { object: 3, to: 2 } }, [pub({ Attached: { object: 3, to: 2 } })]],
    ['an unattach', { Unattach: { object: 3 } }, [pub({ Unattached: { object: 3 } })]],
    [
      'a token',
      { CreateToken: { token: { Common: 'Treasure' }, count: 1 } },
      [pub({ TokenCreated: { object: 9, controller: 1, name: 'Treasure' } })],
    ],
    [
      'a discard',
      { Discard: { object: 1 } },
      [pub({ CardDiscarded: { player: 1, object: 1 } }), zone(1, { Hand: 1 }, { Graveyard: 1 })],
    ],
    [
      'damage',
      { Damage: { source: 1, target: { Player: 0 }, amount: 2 } },
      [pub({ DamageDealt: { source: 1, target: { Player: 0 }, amount: 2 } })],
    ],
    [
      'mana',
      { AddMana: { mana: 'Red', count: 2 } },
      [
        pub({ ManaAdded: { player: 1, mana: 'Red', source: null } }),
        pub({ ManaAdded: { player: 1, mana: 'Red', source: null } }),
      ],
    ],
    [
      'a pump',
      { Pump: { object: 2, power: 1, toughness: 1 } },
      [pub({ EffectCreated: { effect: {} } } as unknown as Event)],
    ],
  ] as [string, ManualAction, EventView[]][])('of %s fold into one line', (_name, what, change) => {
    expect(fold([action(what), ...change])).toHaveLength(1)
  })

  it('two actions in a row are two lines', () => {
    const events = [
      action({ Tap: { object: 4 } }),
      pub({ PermanentTapped: { object: 4 } }),
      action({ Untap: { object: 4 } }),
      pub({ PermanentUntapped: { object: 4 } }),
    ]
    expect(fold(events)).toEqual(['Bo taps Forest (by hand)', 'Bo untaps Forest (by hand)'])
  })

  it('stay as lines when no action told them, as before', () => {
    expect(fold([pub({ PermanentTapped: { object: 4 } })])).toEqual(['Forest becomes tapped'])
  })

  it('marks the line of an action and no other', () => {
    const lines = foldLog(
      log([pub({ LifeLost: { player: 0, amount: 1 } }), action({ Tap: { object: 4 } })]),
      names,
      { seats: [0, 1] },
    )
    expect(lines.map((line) => line.manual)).toEqual([undefined, true])
    expect(lines.every((line) => !line.minor)).toBe(true)
  })
})

describe('rules left to the table', () => {
  const withClauses = {
    ...names,
    clauses: (id: number) =>
      id === 1 ? ['Draw a card.', 'x'.repeat(200)] : id === 2 ? ['Gain 2 life.'] : [],
  }
  const lines = (events: readonly EventView[]) =>
    foldLog(log(events), withClauses, { seats: [0, 1] }).map((line) => line.text)

  it('quotes them after the spell resolves, in a line of their own', () => {
    const [resolves, quote] = lines([pub({ SpellResolved: { object: 2 } })])
    expect(resolves).toBe('Grizzly Bears resolves')
    expect(quote).toBe('Grizzly Bears has rules to apply by hand: “Gain 2 life.”')
  })

  it('quotes them after a land is played', () => {
    expect(lines([pub({ LandPlayed: { player: 1, object: 2 } })]).at(-1)).toMatch(/^Grizzly Bears has rules/)
  })

  it('cuts a long clause and joins several', () => {
    const quote = lines([pub({ SpellResolved: { object: 1 } })]).at(-1) ?? ''
    expect(quote).toMatch(/“Draw a card\.”; “x{159}…”$/)
  })

  it('marks the line and keeps the keys of the lines apart', () => {
    const folded = foldLog(log([pub({ SpellResolved: { object: 2 } })]), withClauses, { seats: [0, 1] })
    expect(folded.map((line) => line.manual)).toEqual([undefined, true])
    expect(new Set(folded.map((line) => line.seq)).size).toBe(2)
  })

  it.each([
    ['a card without clauses', pub({ SpellResolved: { object: 3 } })],
    ['another event of a card with clauses', pub({ PermanentTapped: { object: 2 } })],
  ])('adds nothing for %s', (_name, event) => {
    expect(lines([event])).toHaveLength(1)
  })

  it('adds nothing where the viewer is told no clauses', () => {
    expect(fold([pub({ SpellResolved: { object: 2 } })])).toEqual(['Grizzly Bears resolves'])
  })

  const QUOTE = '“Gain 2 life.”'
  const ENTERS = `Grizzly Bears has rules to apply by hand: ${QUOTE}`
  const CAST = `Grizzly Bears has rules to apply by hand when it resolves: ${QUOTE}`

  it.each<[string, EventView[], string[]]>([
    ['a spell cast', [pub({ SpellCast: { player: 1, object: 2 } })], ['Bo casts Grizzly Bears', CAST]],
    ['a spell resolving', [pub({ SpellResolved: { object: 2 } })], ['Grizzly Bears resolves', ENTERS]],
    ['a land played', [pub({ LandPlayed: { player: 1, object: 2 } })], [expect.any(String), ENTERS]],
    [
      'a card put onto the battlefield by an effect',
      [pub({ ZoneChanged: { object: 2, from: { Graveyard: 1 }, to: 'Battlefield', cause: 'Moved' } })],
      [expect.any(String), ENTERS],
    ],
    [
      'a card moved onto the battlefield by hand, after the sentence of the move',
      [
        action({ Move: { object: 2, to: 'Battlefield' } }),
        pub({ ZoneChanged: { object: 2, from: { Hand: 1 }, to: 'Battlefield', cause: 'Moved' } }),
      ],
      ['Bo moves Grizzly Bears from the hand to the battlefield (by hand)', ENTERS],
    ],
  ])('quotes the clauses of %s, once', (_name, events, expected) => {
    expect(lines(events)).toEqual(expected)
  })

  const cast = pub({ SpellCast: { player: 1, object: 2 } })
  const resolved = pub({ SpellResolved: { object: 2 } })
  const enters = pub({
    ZoneChanged: { object: 2, from: { Graveyard: 1 }, to: 'Battlefield', cause: 'Moved' },
  })
  const dies = pub({ ZoneChanged: { object: 2, from: 'Battlefield', to: { Graveyard: 1 }, cause: 'Moved' } })
  it.each<[string, EventView[], string[]]>([
    ['at the cast and not again as it resolves', [cast, resolved], [CAST]],
    ['as it resolves where the cast is no longer in the log', [resolved], [ENTERS]],
    ['again once it has been away', [cast, resolved, dies, enters], [CAST, ENTERS]],
    ['again when it is cast again', [cast, resolved, dies, cast], [CAST, CAST]],
  ])('tells the rules of a card %s', (_when, events, expected) => {
    expect(lines(events).filter((line) => line.includes('rules to apply by hand'))).toEqual(expected)
  })

  it.each([
    [
      'a card moved to a graveyard',
      pub({ ZoneChanged: { object: 2, from: 'Stack', to: { Graveyard: 1 }, cause: 'Moved' } }),
    ],
    [
      'a card moved to the hand',
      pub({ ZoneChanged: { object: 2, from: 'Battlefield', to: { Hand: 1 }, cause: 'Moved' } }),
    ],
    ['a card without clauses cast', pub({ SpellCast: { player: 1, object: 3 } })],
    [
      'a card without clauses entering',
      pub({ ZoneChanged: { object: 3, from: { Hand: 1 }, to: 'Battlefield', cause: 'Moved' } }),
    ],
    ['a card moved by hand to a graveyard', action({ Move: { object: 2, to: 'Graveyard' } })],
  ])('adds no line for %s', (_name, event) => {
    expect(lines([event]).filter((line) => line.includes('rules to apply by hand'))).toEqual([])
  })

  it('keeps the keys of the lines apart for a card cast, resolved and entered', () => {
    const folded = foldLog(
      log([pub({ SpellCast: { player: 1, object: 2 } }), pub({ SpellResolved: { object: 2 } })]),
      withClauses,
      { seats: [0, 1] },
    )
    expect(new Set(folded.map((line) => line.seq)).size).toBe(folded.length)
  })
})

describe('a viewer who cannot see the card', () => {
  it('reads the move from its hidden twin and the zone it left', () => {
    const events = [
      hid({ ManualMove: { player: 1, to: 'LibraryTop' } }),
      hid({ ZoneChanged: { from: { Hand: 1 }, to: { Library: 1 }, cause: 'Moved' } }),
    ]
    expect(fold(events)).toEqual(['Bo moves a card from the hand to the top of the library (by hand)'])
  })

  it('reads a tutor from its hidden twin and folds the move and the shuffle', () => {
    const events = [
      hid({ ManualTutor: { player: 1 } }),
      hid({ ZoneChanged: { from: { Library: 1 }, to: { Hand: 1 }, cause: 'Moved' } }),
      hid({ LibraryShuffled: { player: 1 } }),
    ]
    expect(fold(events)).toEqual(['Bo puts a card from their library into their hand and shuffles (by hand)'])
  })

  it('names the zone a card left to enter under another seat', () => {
    const events = [
      action({ GiveControl: { object: 2, to: 0 } }),
      pub({ ZoneChanged: { object: 2, from: { Graveyard: 1 }, to: 'Battlefield', cause: 'Moved' } }),
      pub({ Entered: { object: 2, tapped: false, controller: 0 } }),
    ]
    expect(fold(events)).toEqual([
      'Bo puts Grizzly Bears from the graveyard onto the battlefield under Ana’s control (by hand)',
    ])
  })

  it('reads a hidden move with no change after it on its own', () => {
    expect(fold([hid({ ManualMove: { player: 1, to: 'Hand' } })])).toEqual([
      'Bo moves a card to the hand (by hand)',
    ])
  })

  it('folds a draw told as hidden card draws', () => {
    const events = [
      action({ Draw: { count: 2 } }),
      hid({ CardDrawn: { player: 1 } }),
      hid({ CardDrawn: { player: 1 } }),
    ]
    expect(fold(events)).toEqual(['Bo draws 2 cards (by hand)'])
  })
})
