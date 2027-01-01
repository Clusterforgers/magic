/** Goal: under the head of a turn of the viewer the log says what each other seat cast and whom it attacked since the viewer's last turn, and what left the table by whose doing, who is out, and what the viewer lost (a creature that died of damage and a token among it, cards milled), equal names counted and long lists cut to a number; it starts after the viewer's own turn, tells only public events, stays away in the first turn and for a spectator, and says so when nothing happened; a summary that was told stays as it was once the log drops the lines it was read from. */
import { describe, expect, it } from 'vitest'
import { NO_ROUND } from '@/play/round'
import type { Round } from '@/play/round'
import type { LogEntry } from '@/play/store'
import type { DamageForm, Event, ObjectId } from '@/protocol/generated'
import type { EventNames } from './eventText'
import { sinceLastTurn } from './sinceTurn'
import { foldLog } from './logFold'
import type { Summaries } from './logFold'

const CARDS: Record<ObjectId, string> = {
  1: 'Shock',
  2: 'Opt',
  3: 'Goblin',
  4: 'Goblin',
  5: 'Goblin',
  6: 'Bear',
  7: 'Elf',
  8: 'Sol Ring',
  9: 'Murder',
  20: 'Ape',
  21: 'Ape',
}
const MINE = new Set([6, 7, 8])
const seats = ['Ann', 'Bo', 'Cy', 'Di']

const turn = (number: number, active: number): Event => ({ TurnBegan: { number, active } })
const cast = (player: number, object: number): Event => ({ SpellCast: { player, object } })
const attack = (player: number, ids: number[], at: number): Event => ({
  AttackersDeclared: { player, attackers: ids.map((id) => [id, { Player: at }]) },
})
const dies = (object: number): Event => ({
  ZoneChanged: { object, from: 'Battlefield', to: { Graveyard: 0 }, cause: 'Destroyed' },
})
/** A death by state-based actions, which the engine tells as this event alone. */
const died = (object: number): Event => ({ CreatureDied: { object, cause: 'LethalDamage' } })
const token = (object: number, controller: number): Event =>
  ({ TokenCreated: { object, controller, name: CARDS[object] ?? '' } }) as Event
const mills = (object: number, player: number): Event => ({
  ZoneChanged: { object, from: { Library: player }, to: { Graveyard: player }, cause: 'Milled' },
})
const life = (player: number, amount: number): Event =>
  amount < 0 ? { LifeLost: { player, amount: -amount } } : { LifeGained: { player, amount } }
const hurt = (player: number, amount: number, form?: DamageForm): Event => ({
  DamageDealt: { source: 3, target: { Player: player }, amount, ...(form === undefined ? {} : { form }) },
})

const NAMES_OF: EventNames = {
  seat: (seat) => seats[seat] ?? '?',
  card: (id) => CARDS[id] ?? 'a card',
  // A token that is gone is no object of the view, so nobody knows its owner.
  owner: (id) => (id >= 20 ? undefined : MINE.has(id) ? 0 : 1),
}

/** The summary under the last turn head of a log of `events`. */
function summary(events: readonly Event[], viewer: number | null = 0, first = 0): string[] {
  const log = events.map(
    (event, index): LogEntry => ({ seq: first + index, event: { Public: event } }) as LogEntry,
  )
  const lines = foldLog(log, NAMES_OF, { seats: [0, 1, 2, 3], viewer })
  const head = lines.findLastIndex((line) => line.kind === 'turn')
  return lines.slice(head + 1).map((line) => {
    expect(line.kind).toBe('since')
    return line.text
  })
}

const HEAD = 'Since your last turn'

describe('since your last turn', () => {
  it.each<[string, Event[], string[]]>([
    ['nothing', [], ['No spells and no attacks']],
    ['a spell', [cast(1, 1)], ['Bo: cast Shock']],
    [
      'spells of two',
      [cast(1, 1), turn(3, 2), cast(2, 2), cast(1, 9)],
      ['Bo: cast Shock and Murder', 'Cy: cast Opt'],
    ],
    [
      'an attack at you',
      [attack(1, [3, 4, 5], 0), life(0, -3)],
      ['You: −3 life', 'Bo: attacked you with Goblin ×3'],
    ],
    ['an attack at another', [attack(1, [3, 4, 5], 2), life(2, -3)], ['Bo: attacked Cy with Goblin ×3']],
    [
      'your losses',
      [cast(1, 9), dies(6), dies(8), dies(3)],
      ['You: lost Bear and Sol Ring', 'Bo: cast Murder'],
    ],
    [
      'your creatures that died of damage',
      [cast(1, 1), died(6), died(3), died(7)],
      ['You: lost Bear and Elf', 'Bo: cast Shock'],
    ],
    [
      'your token that died, and not that of another',
      [token(20, 0), token(21, 1), died(20), died(21)],
      ['You: lost Ape'],
    ],
    ['cards milled from your library', [mills(8, 0), mills(6, 0), mills(1, 1)], ['You: 2 cards milled']],
    ['one card milled', [mills(8, 0)], ['You: 1 card milled']],
    [
      'a permanent back in your hand',
      [dies(6), { ZoneChanged: { object: 8, from: 'Battlefield', to: { Hand: 0 }, cause: 'Moved' } }],
      ['You: lost Bear; back in hand: Sol Ring'],
    ],
    [
      'a permanent that left and came back',
      [dies(6), { ZoneChanged: { object: 6, from: { Graveyard: 0 }, to: 'Battlefield', cause: 'Moved' } }],
      ['No spells and no attacks'],
    ],
    ['damage to you', [hurt(0, 4), hurt(0, 3), life(0, 2)], ['You: −5 life']],
    ['damage to another', [hurt(1, 4)], ['No spells and no attacks']],
    ['infect', [hurt(0, 4, 'Infect')], ['No spells and no attacks']],
    ['damage that costs double', [hurt(0, 4, { LossTimes: 2 })], ['You: −8 life']],
    ['your life', [life(0, -5), life(0, 2)], ['You: −3 life']],
    ['your own answer', [cast(0, 1)], ['No spells and no attacks']],
    ['a player who lost', [{ PlayerLost: { player: 3, reason: 'Conceded' } }], ['Di: conceded']],
  ])('tells %s', (_name, events, lines) => {
    expect(summary([turn(1, 0), cast(0, 2), dies(7), turn(2, 1), ...events, turn(5, 0)])).toEqual([
      HEAD,
      ...lines,
    ])
  })

  it('cuts a long list to its first names and a number', () => {
    const spells = [1, 2, 3, 4, 6, 7, 9].map((id) => cast(1, id))
    expect(summary([turn(1, 0), turn(2, 1), ...spells, turn(5, 0)])[1]).toBe(
      'Bo: cast Shock, Opt, Goblin ×2 and 3 more',
    )
  })

  it('stays away in the first turn, for a spectator and in the turns of others', () => {
    expect(summary([turn(1, 0)])).toEqual([])
    expect(summary([turn(1, 1), cast(1, 1), turn(2, 0)])).toEqual([])
    expect(summary([turn(1, 0), turn(2, 1), cast(1, 1), turn(5, 0)], null)).toEqual([])
    expect(summary([turn(1, 0), cast(0, 1), turn(2, 1)])).toEqual([])
  })

  it('stays away in an extra turn that nobody came between', () => {
    expect(summary([turn(1, 0), turn(2, 1), turn(5, 0), cast(0, 1), turn(6, 0)])).toEqual([])
  })

  it.each<[string, Event]>([
    ['a spell', cast(0, 8)],
    ['an attack', attack(0, [6], 1)],
    ['a land', { LandPlayed: { player: 0, object: 7 } } as Event],
  ])('leaves out the rest of their own turn where a cut log begins within it: %s', (_what, own) => {
    const events = [own, hurt(1, 4), turn(2, 1), cast(1, 1), turn(3, 0)]
    const log = events.map((event, at) => ({ seq: at + 50, event: { Public: event } }) as LogEntry)
    expect(sinceLastTurn(log, 4, NAMES_OF, 0)).toEqual(['Bo: cast Shock'])
  })

  it('tells what is left of a log that no longer reaches back', () => {
    expect(summary([cast(1, 1), turn(4, 3), turn(5, 0)], 0, 300)).toEqual([HEAD, 'Bo: cast Shock'])
  })
})

describe('a summary that was told', () => {
  const events = [turn(1, 0), turn(2, 1), cast(1, 1), hurt(0, 4), cast(1, 9), turn(3, 0)]
  const log = events.map((event, seq) => ({ seq, event: { Public: event } }) as LogEntry)
  const told = (entries: readonly LogEntry[], summaries?: Summaries): string[] =>
    foldLog(entries, NAMES_OF, { seats: [0, 1], viewer: 0, summaries })
      .filter(({ kind, text }) => kind === 'since' && text !== HEAD)
      .map(({ text }) => text)
  const whole = ['You: −4 life', 'Bo: cast Shock and Murder']

  it.each([1, 2, 3, 4, 5])('stays as it was once the log dropped its oldest %i lines', (dropped) => {
    const summaries: Summaries = new Map()
    expect(told(log, summaries)).toEqual(whole)
    expect(told(log.slice(dropped), summaries)).toEqual(whole)
  })

  it('is told anew where the log reaches as far back as before', () => {
    const summaries: Summaries = new Map()
    told(log, summaries)
    const other = log.map((entry, at) => (at === 4 ? { ...entry, event: { Public: cast(1, 2) } } : entry))
    expect(told(other as LogEntry[], summaries)).toEqual(['You: −4 life', 'Bo: cast Shock and Opt'])
  })

  it.each([
    ['the first turn of a game', 1, undefined],
    ['an extra turn', 2, 0],
  ])('is not told on %s, whatever the page kept', (_, number, active) => {
    const turns = Array.from({ length: number }, (_, at) => ({
      seq: at,
      event: { Public: { TurnBegan: { active: 0, number: at + 1 } } },
    })) as LogEntry[]
    const live = { turn: number, round: { ...NO_ROUND, active } }
    const lines = foldLog(turns, NAMES_OF, { seats: [0, 1], viewer: 0, live })
    expect(lines.filter(({ kind }) => kind === 'since')).toEqual([])
  })

  it('is read from the round the page kept where that is longer than the log, and stays so', () => {
    const summaries: Summaries = new Map()
    const round = { ...NO_ROUND, active: 1, casts: [{ seat: 1, id: 9, card: 'Murder' }] }
    const lines = (live?: { turn: number; round: Round }): string[] =>
      foldLog(log.slice(3), NAMES_OF, { seats: [0, 1], viewer: 0, summaries, live })
        .filter(({ kind, text }) => kind === 'since' && text !== HEAD)
        .map(({ text }) => text)
    expect(lines({ turn: 3, round })).toEqual(['Bo: cast Murder'])
    // The turn is over and the page keeps another round; the log has dropped lines since.
    expect(
      foldLog(log.slice(4), NAMES_OF, { seats: [0, 1], viewer: 0, summaries, live: { turn: 5, round } })
        .filter(({ kind, text }) => kind === 'since' && text !== HEAD)
        .map(({ text }) => text),
    ).toEqual(['Bo: cast Murder'])
  })
})
