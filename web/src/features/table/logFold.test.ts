// Goal: the log says nothing of a round of priority everybody passed (what resolves or the next step says it), "Bo and Cy pass" when an action cut the round short, nothing at all for a seat receiving priority, for the game's own housekeeping (untapping in the untap step, mana that empties, the end of combat and of effects, damage assigned, the cards that leave with a player) or for the bookkeeping of a resolution step, a trigger or a cast is one line until it does something, an activated ability is never said twice, an attack a team does not make is told once, a trigger names its targets in its own line, an answer names what asked, and every other line as it was, for 2 and 4 seats and for a game that has lost a seat; an attachment that moves says from which host, as far as the log has told.
import { describe, expect, it } from 'vitest'
import type { HostRef } from '@/play/hosts'
import type { LogEntry } from '@/play/store'
import type { EventView, PlayerId } from '@/protocol/generated'
import { begin, grant, pass, pub, round, stepRound } from '@/test-utils/turnEvents'
import { foldLog } from './logFold'
import type { FoldedLine } from './logFold'

const NAMES = ['Alice', 'Bo', 'Cy', 'Dee']
const names = { seat: (seat: PlayerId) => NAMES[seat] ?? `Seat ${seat}`, card: (id: number) => `Card ${id}` }

const cast = (player: PlayerId, object: number): EventView => pub({ SpellCast: { player, object } })
const resolved = (object: number): EventView => pub({ SpellResolved: { object } })
const resolving = (object: number): EventView => pub({ ResolutionBegan: { object } })
const life = (player: PlayerId, amount: number): EventView => pub({ LifeLost: { player, amount } })

/** The events as log entries at positions 0, 1, 2 ... */
const logOf = (events: readonly EventView[]): LogEntry[] => events.map((event, seq) => ({ seq, event }))

/** The folded lines of a log, as "text" or "text [seats]" for a line of passes. */
function fold(events: readonly EventView[], seats: readonly PlayerId[]): string[] {
  return foldLog(logOf(events), names, { seats }).map((line: FoldedLine) =>
    line.passed.length === 0 ? line.text : `${line.text} [${line.passed.join(',')}]`,
  )
}

const ended = (object: number): EventView => pub({ ResolutionEnded: { object, outcome: 'Resolved' } })

const seatsOf = (count: number): PlayerId[] => Array.from({ length: count }, (_, seat) => seat)

describe.each([2, 4])('the log of a %i seat game', (count) => {
  const seats = seatsOf(count)
  const all = seats.map((seat) => pass(seat))

  it('leaves out a step that went by with everybody passing, however many seats pass', () => {
    const events = [...stepRound('Upkeep', 0, count), ...stepRound('Draw', 0, count)]
    expect(fold(events, seats)).toEqual([])
  })

  it('says nothing of the round in which everybody let a spell resolve', () => {
    const events = [cast(0, 7), ...round(0, count), resolved(7)]
    expect(fold(events, seats)).toEqual(['Alice casts Card 7', 'Card 7 resolves'])
  })

  it('leaves out the bookkeeping of a resolution step between the lines of what it did', () => {
    const events = [
      resolving(7),
      life(1, 2),
      pub({ StepDone: { position: [1], bound: [], snapshots: [] } }),
      life(1, 1),
    ]
    expect(fold(events, seats)).toEqual(['Card 7 resolves', 'Bo loses 2 life', 'Bo loses 1 life'])
  })

  it('tells once that a team stays at home, and of a head that attacks beside one that does not', () => {
    const chosen = (player: PlayerId, attackers: [number, { Player: PlayerId }][]): EventView =>
      pub({ AttackersChosen: { player, attackers } })
    const declared = (player: PlayerId, attackers: [number, { Player: PlayerId }][]): EventView =>
      pub({ AttackersDeclared: { player, attackers } })
    expect(fold([chosen(0, []), declared(0, [])], seats)).toEqual(["Alice doesn't attack"])
    const attack: [number, { Player: PlayerId }][] = [[7, { Player: 1 }]]
    // Told while the other head still chooses, and by the declaration alone once it is made.
    const waits = [chosen(0, attack), chosen(1, [])]
    expect(fold(waits, seats)).toEqual(['Alice chooses to attack Bo with Card 7'])
    expect(fold([...waits, declared(0, attack)], seats)).toEqual(['Alice attacks Bo with Card 7'])
    const refused = pub({ AttackChoicesRefused: { reason: 'no' } })
    expect(fold([...waits, refused], seats)[0]).toBe('Alice chooses to attack Bo with Card 7')
  })

  it('tells an ability the game could not run in full weight between the steps it did and the end of its resolution', () => {
    const events = [
      resolving(7),
      life(1, 2),
      pub({ StepDone: { position: [1], bound: [], snapshots: [] } }),
      pub({ AbilityLeftToTable: { source: { id: 7, counter: 0 }, controller: 0, text: 'Bo loses 3 life.' } }),
      pub({ ResolutionEnded: { object: 7, outcome: 'Resolved' } }),
    ]
    expect(fold(events, seats)).toEqual([
      'Card 7 resolves',
      'Bo loses 2 life',
      "Card 7's ability could not be run by the game: apply its text by hand",
    ])
    const folded = foldLog(logOf(events), names, { seats })
    expect(folded.map((line) => line.minor)).toEqual([true, false, false])
  })

  it('counts a round the same with or without the grants, and a seat that passes twice once', () => {
    const events = [cast(0, 7), ...all, pass(0), resolving(7), resolved(7), ended(7)]
    expect(fold(events, seats)).toEqual(['Alice casts Card 7', 'Card 7 resolves'])
  })

  it('keeps the lines that are worth reading, in order, between the folds', () => {
    const events = [
      begin('DeclareAttackers'),
      ...round(0, count),
      cast(0, 7),
      ...round(0, count),
      resolved(7),
      life(1, 3),
      ...round(0, count),
      begin('End'),
    ]
    expect(fold(events, seats)).toEqual([
      'Declare attackers',
      'Alice casts Card 7',
      'Card 7 resolves',
      'Bo loses 3 life',
    ])
  })

  it('waits for the event after a round before it says what the round was', () => {
    const events = [cast(0, 7), ...round(0, count)]
    expect(fold(events, seats)).toEqual(['Alice casts Card 7'])
    expect(fold([...events, resolved(7)], seats)).toHaveLength(2)
  })
})

describe('a round an action cut short', () => {
  it('names the seats that passed before it, in order, and the seats that passed after it', () => {
    const seats = seatsOf(4)
    const events = [
      cast(0, 7),
      pass(1),
      pass(2),
      cast(3, 8),
      ...seats.map((seat) => pass(seat)),
      resolving(8),
      ended(8),
    ]
    expect(fold(events, seats)).toEqual([
      'Alice casts Card 7',
      'Bo and Cy pass [1,2]',
      'Dee casts Card 8',
      'Card 8 resolves',
    ])
  })

  it('says "passes" for one seat', () => {
    expect(fold([cast(0, 7), pass(1), cast(0, 8)], seatsOf(2))).toEqual([
      'Alice casts Card 7',
      'Bo passes [1]',
      'Alice casts Card 8',
    ])
  })

  it('drops a grant that was not followed by a pass', () => {
    expect(fold([grant(1), cast(1, 7)], seatsOf(2))).toEqual(['Bo casts Card 7'])
  })
})

describe('a game that has lost a seat', () => {
  it('says nothing of a round in which the seats left all passed', () => {
    const left = [0, 1, 3]
    const events = [cast(0, 7), pass(0), pass(1), pass(3), resolved(7)]
    expect(fold(events, left)).toEqual(['Alice casts Card 7', 'Card 7 resolves'])
  })

  it('names the seats of a round while a seat that is left still has to pass', () => {
    const events = [cast(0, 7), pass(0), pass(1), resolved(7)]
    expect(fold(events, [0, 1, 3])).toEqual([
      'Alice casts Card 7',
      'Alice and Bo pass [0,1]',
      'Card 7 resolves',
    ])
  })
})

describe('a long log', () => {
  it('folds the eight lines a step takes with four seats, and the step with them, to nothing, and keeps one line for each spell passed', () => {
    const steps = ['Upkeep', 'Draw', 'Main1', 'BeginCombat', 'DeclareAttackers', 'End'] as const
    const events = steps.flatMap((step) => stepRound(step, 0, 4))
    events.splice(9, 0, cast(0, 1), ...round(0, 4), resolved(1))
    const lines = fold(events, seatsOf(4))
    expect(events.length).toBeGreaterThan(50)
    expect(lines).toEqual(['Upkeep', 'Alice casts Card 1', 'Card 1 resolves'])
    expect(lines.some((line) => line.includes('priority'))).toBe(false)
  })
})

describe('an attachment in the log', () => {
  const attach = (object: number, to: number, hostBefore?: HostRef | null): LogEntry => ({
    seq: object * 10 + to,
    event: pub({ Attached: { object, to } }),
    ...(hostBefore === undefined ? {} : { hostBefore }),
  })
  const lines = (log: readonly LogEntry[]): string[] =>
    foldLog(log, names, { seats: seatsOf(2) }).map((line) => line.text)

  it.each<[string, HostRef | null | undefined, string]>([
    ['from a creature to another', { card: 1 }, 'Card 7 moves from Card 1 to Card 2'],
    ['from a player to a creature', { player: 1 }, 'Card 7 moves from Bo to Card 2'],
    ['from nothing', null, 'Card 7 is attached to Card 2'],
    ['from a host the log was not told of', undefined, 'Card 7 becomes attached to Card 2'],
  ])('says an attachment that moves %s', (_name, hostBefore, text) => {
    expect(lines([attach(7, 2, hostBefore)])).toEqual([text])
  })

  it('says once that an Aura resolves and what it is on', () => {
    const resolves: LogEntry = { seq: 1, event: pub({ SpellResolved: { object: 7 } }) }
    expect(lines([resolves, attach(7, 2, null)])).toEqual(['Card 7 is attached to Card 2'])
    expect(lines([resolves, attach(8, 2, null)])).toEqual(['Card 7 resolves', 'Card 8 is attached to Card 2'])
  })

  it('says a move to a player and an unattach in their usual words', () => {
    const onPlayer: LogEntry = {
      seq: 1,
      event: pub({ AttachedToPlayer: { object: 7, player: 1 } }),
      hostBefore: { card: 1 },
    }
    const away: LogEntry = { seq: 2, event: pub({ Unattached: { object: 7 } }) }
    expect(lines([onPlayer, away])).toEqual(['Card 7 moves from Card 1 to Bo', 'Card 7 comes off'])
  })
})

describe('the damage triggers of a creature and its token copies', () => {
  const ref = (id: number) => ({ id, counter: 0 })
  const made = (object: number): EventView =>
    pub({ TokenCreated: { object, controller: 0, name: 'Card 90', tapped: true, copy_of: ref(90) } })
  const triggered = (source: number, hurt: PlayerId): EventView =>
    pub({
      AbilityTriggered: {
        source: ref(source),
        ability: 2,
        controller: 0,
        cause: {
          subjects: [{ Player: hurt }],
          snapshots: [],
          amount: 4,
          source: ref(source),
        },
        snapshot: {
          id: source,
          counter: 0,
          controller: 0,
          owner: 0,
          zone: 'Battlefield',
          characteristics: { types: 4, colors: 0, power: 4, toughness: 4, abilities: [] },
          counters: [],
          attachments: [],
        },
      },
    })

  it('names which one triggered, the copies as copies, and whom its damage hurt', () => {
    const log = logOf([made(410), made(411), triggered(90, 1), triggered(410, 2), triggered(411, 2)])
    const lines = foldLog(log, names, { seats: seatsOf(4) }).map((line) => line.text)
    expect(lines.slice(1)).toEqual([
      "Card 90's ability triggers on 4 damage to Bo",
      "Card 410's ability (token copy) triggers on 4 damage to Cy",
      "Card 411's ability (token copy) triggers on 4 damage to Cy",
    ])
  })
})

describe('the log of a trigger', () => {
  const source = { id: 5, counter: 0 }
  const triggers = pub({
    AbilityTriggered: { source, controller: 1, ability: 0, cause: { subjects: [] } },
  } as never)
  const put = (targets?: number[]): EventView =>
    pub({
      AbilityPutOnStack: {
        object: 90,
        source,
        controller: 1,
        ability: 0,
        cause: { subjects: [] },
        ...(targets === undefined
          ? {}
          : { choices: { targets: [targets.map((id) => ({ Object: { id, counter: 0 } }))] } }),
      },
    } as never)
  const starts = resolving(90)
  const ends = (outcome: string): EventView => pub({ ResolutionEnded: { object: 90, outcome } } as never)
  const answer = (choice: object): EventView => pub({ ChoiceMade: { player: 1, choice } } as never)
  const began = "Card 5's ability resolves"
  const read = (...events: EventView[]) => fold(events, seatsOf(4))

  it.each<[string, EventView[], string[]]>([
    ['is one line until it resolves', [triggers, put()], ["Card 5's ability triggers"]],
    [
      'says at what it goes on the stack in the same line',
      [triggers, put([7])],
      ["Card 5's ability triggers targeting Card 7"],
    ],
    [
      'says that it is on the stack when its trigger is not told',
      [put()],
      ["Card 5's ability goes on the stack"],
    ],
    [
      'has the second of two on the stack go unsaid as the first',
      [triggers, triggers, put(), put()],
      ["Card 5's ability triggers 2 times"],
    ],
    [
      'ends with what it did',
      [put(), starts, life(0, 2), ends('Resolved')].slice(1),
      [began, 'Alice loses 2 life'],
    ],
    ['says that it ended when it did nothing', [starts, ends('Resolved')], [began]],
    [
      'says that it was stopped',
      [starts, life(0, 2), ends('Lapsed')],
      [began, 'Alice loses 2 life', 'lapsed'],
    ],
  ])('%s', (_what, events, expected) => {
    const lines = read(...events).map((line) =>
      line
        .replace('Card 90 resolves', "Card 5's ability resolves")
        .replace(/^.*its condition is no longer true$/, 'lapsed'),
    )
    expect(lines).toEqual(expected)
  })

  it.each<[string, object, string]>([
    ['a yes', { YesNo: true }, 'Bo answers yes to Card 5'],
    ['a no', { YesNo: false }, 'Bo answers no to Card 5'],
    ['nothing chosen', { Cards: [] }, 'Bo chooses nothing for Card 5'],
    ['a card', { Cards: [7] }, 'Bo chooses Card 7 for Card 5'],
    ['a number', { Number: 3 }, 'Bo chooses 3 for Card 5'],
    ['an order, which says itself what it is', { Order: [1, 2] }, 'Bo puts 2 cards in order'],
  ])('names what asked for %s', (_what, choice, expected) => {
    expect(read(put(), starts, answer(choice)).at(-1)).toBe(expected)
    // Nothing asks while nothing resolves.
    expect(read(answer(choice))).toEqual([expected.replace(/ (?:to|for) Card 5$/, '')])
  })

  it('leaves out what a source takes note of, seen or hidden', () => {
    const noted = { Remembered: { source, objects: [7], values: [] } }
    expect(read(starts, pub(noted as never), { Hidden: { Remembered: { count: 1 } } } as never)).toHaveLength(
      1,
    )
  })

  it('tells no damage for a trigger on becoming a target', () => {
    const cause = { source, subjects: [{ Player: 1 }] }
    expect(read(pub({ AbilityTriggered: { source, controller: 1, ability: 0, cause } } as never))).toEqual([
      "Card 5's ability triggers",
    ])
  })
})

describe("the game's own housekeeping", () => {
  const untapped = (object: number): EventView => pub({ PermanentUntapped: { object } })
  const emptied = (more: object = {}): EventView => pub({ ManaPoolEmptied: { player: 0, ...more } } as never)

  it.each<[string, EventView[], string[]]>([
    [
      'what untaps in the untap step',
      [pub({ TurnBegan: { number: 2, active: 0 } }), begin('Untap'), untapped(3), untapped(4)],
      ["Turn 2 begins: Alice's turn"],
    ],
    ['what an effect untaps stays', [begin('Main1'), untapped(3)], ['Card 3 becomes untapped']],
    ['mana that empties', [emptied()], []],
    ['mana that stays or turns', [emptied({ kept: ['Green'] })], ["Alice's mana pool empties except {G}"]],
    ['the end of combat and of the damage', [pub('CombatEnded'), pub('DamageCleared')], []],
    [
      'damage assigned, which is dealt right after',
      [pub({ DamageAssigned: { attacker: 1, assignment: [[2, 3]] } })],
      [],
    ],
    ['a seat with nothing to attack with', [pub({ NothingToDo: { player: 0, kind: 'Attack' } })], []],
    [
      'the cards that leave with a player',
      [pub({ ObjectLeftGame: { object: 3 } }), { Hidden: 'ObjectLeftGame' }],
      [],
    ],
    ['a choice whose outcome is all the viewer learns', [{ Hidden: { ChoiceMade: { player: 1 } } }], []],
  ])('%s', (_what, events, expected) => {
    expect(fold(events, seatsOf(2))).toEqual(expected)
  })
})

describe('an activated ability', () => {
  const source = { id: 5, counter: 0 }
  const uses = pub({ AbilityActivated: { player: 0, source, ability: 0 } } as never)
  const put = (object: number, cause?: object): EventView =>
    pub({
      AbilityPutOnStack: { object, source, controller: 0, ability: 0, ...(cause && { cause }) },
    } as never)

  it('goes on the stack without a line of its own', () => {
    expect(fold([uses, put(90)], seatsOf(2))).toEqual(['Alice activates Card 5'])
  })

  it('keeps the line of another that goes on the stack after it', () => {
    const lines = fold([uses, put(90), grant(1), put(91)], seatsOf(2))
    expect(lines).toEqual(['Alice activates Card 5', "Card 5's ability goes on the stack"])
  })

  it('says that it resolves only where it does nothing else', () => {
    expect(fold([uses, put(90), resolving(90), life(1, 2), ended(90)], seatsOf(2))).toEqual([
      'Alice activates Card 5',
      'Bo loses 2 life',
    ])
    expect(fold([uses, put(90), resolving(90), ended(90)], seatsOf(2))).toHaveLength(2)
    // Another play in between: the line says which of the two resolves.
    expect(fold([uses, put(90), cast(1, 7), resolving(90), life(1, 2), ended(90)], seatsOf(2))).toHaveLength(
      4,
    )
  })
})

describe('what enters tapped', () => {
  const moved = (object: number): EventView =>
    pub({ ZoneChanged: { object, from: { Library: 0 }, to: 'Battlefield', cause: 'Moved' } } as never)
  const entered = (object: number, controller: PlayerId, tapped = true): EventView =>
    pub({ Entered: { object, tapped, controller } } as never)
  const land = (player: PlayerId, object: number): EventView => pub({ LandPlayed: { player, object } })

  it.each<[string, EventView[], string[]]>([
    ['a land its player plays', [land(0, 3), entered(3, 0)], ['Alice plays Card 3', 'Card 3 enters tapped']],
    [
      'a card put there, in one line',
      [land(0, 3), moved(4), entered(4, 0)],
      ['Alice plays Card 3', 'Card 4 enters tapped'],
    ],
    [
      'a card under the control of another',
      [land(0, 3), moved(4), entered(4, 1)],
      ['Alice plays Card 3', "Card 4 enters tapped under Bo's control"],
    ],
    ['a card that enters untapped', [moved(4)], ['Card 4 enters the battlefield']],
  ])('%s', (_what, events, expected) => {
    expect(fold(events, seatsOf(2))).toEqual(expected)
  })
})

describe('one thing told in one line', () => {
  const discard = (player: PlayerId, object: number): EventView =>
    pub({ CardDiscarded: { player, object } } as never)
  const found = (cards: number[]): EventView => pub({ CardsFound: { player: 0, cards } } as never)
  const moved = (object: number): EventView =>
    pub({ ZoneChanged: { object, from: { Library: 0 }, to: 'Battlefield', cause: 'Moved' } } as never)
  const clue = pub({ TokenCreated: { object: 5, controller: 0 } } as never)
  const investigated = pub({ Investigated: { player: 0 } } as never)

  it.each<[string, EventView[], number]>([
    ['cards one player discards', [discard(0, 3), discard(0, 4), discard(0, 5)], 1],
    ['cards two players discard', [discard(0, 3), discard(1, 4)], 2],
    ['a card found that the next line names', [found([3]), moved(3)], 1],
    ['a card found that nothing names', [found([3])], 1],
    ['a card found before another moves', [found([3]), moved(4)], 2],
    ['a Clue made by an investigation', [clue, investigated], 1],
    ['an investigation that made nothing', [investigated], 1],
  ])('%s', (_what, events, count) => {
    expect(fold(events, seatsOf(2))).toHaveLength(count)
  })

  it('names every card of a discard', () => {
    expect(fold([discard(0, 3), discard(0, 4), discard(0, 5)], seatsOf(2))).toEqual([
      'Alice discards Card 3, Card 4 and Card 5',
    ])
  })
})

describe('an option chosen', () => {
  const chose = (option: object): EventView[] => [
    pub({ ChoiceMade: { player: 1, choice: { Option: 1 } } }),
    pub({ OptionTaken: { player: 1, option } } as never),
  ]
  it.each<[object, string]>([
    [{ Label: 'time' }, 'Bo chooses time'],
    [{ Label: 'Destroy it' }, 'Bo chooses “Destroy it”'],
    [{ Color: 'Blue' }, 'Bo chooses blue'],
    [{ Player: 0 }, 'Bo chooses Alice'],
  ])('%j reads in its words, once', (option, text) => {
    expect(fold(chose(option), seatsOf(2))).toEqual([text])
  })
})
