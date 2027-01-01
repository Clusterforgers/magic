/** Goal: under the head of a turn of the viewer the log says what each other seat cast and attacked the viewer with since the viewer's last turn, who is out, and what the viewer lost (a creature that died of damage and a token among it, cards milled), equal names counted and long lists cut to a number; it starts after the viewer's own turn, tells only public events, stays away in the first turn and for a spectator, and says so when nothing happened; a summary that was told stays as it was once the log drops the lines it was read from. */
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { DamageForm, Event, ObjectId } from '@/protocol/generated'
import type { EventNames } from './eventText'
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
    ['nothing', [], ['No spells, and nobody attacked you']],
    ['a spell', [cast(1, 1)], ['Bo: cast Shock']],
    [
      'spells of two',
      [cast(1, 1), turn(3, 2), cast(2, 2), cast(1, 9)],
      ['Bo: cast Shock and Murder', 'Cy: cast Opt'],
    ],
    [
      'an attack at you',
      [attack(1, [3, 4, 5], 0), life(0, -3)],
      ['Bo: attacked you with Goblin ×3', 'You: −3 life'],
    ],
    ['an attack at another', [attack(1, [3, 4, 5], 2), life(2, -3)], ['No spells, and nobody attacked you']],
    [
      'your losses',
      [cast(1, 9), dies(6), dies(8), dies(3)],
      ['Bo: cast Murder', 'You: lost Bear and Sol Ring'],
    ],
    [
      'your creatures that died of damage',
      [cast(1, 1), died(6), died(3), died(7)],
      ['Bo: cast Shock', 'You: lost Bear and Elf'],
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
      ['No spells, and nobody attacked you'],
    ],
    ['damage to you', [hurt(0, 4), hurt(0, 3), life(0, 2)], ['You: −5 life']],
    ['damage to another', [hurt(1, 4)], ['No spells, and nobody attacked you']],
    ['infect', [hurt(0, 4, 'Infect')], ['No spells, and nobody attacked you']],
    ['damage that costs double', [hurt(0, 4, { LossTimes: 2 })], ['You: −8 life']],
    ['your life', [life(0, -5), life(0, 2)], ['You: −3 life']],
    ['your own answer', [cast(0, 1)], ['No spells, and nobody attacked you']],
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
  const whole = ['Bo: cast Shock and Murder', 'You: −4 life']

  it.each([1, 2, 3, 4, 5])('stays as it was once the log dropped its oldest %i lines', (dropped) => {
    const summaries: Summaries = new Map()
    expect(told(log, summaries)).toEqual(whole)
    expect(told(log.slice(dropped), summaries)).toEqual(whole)
  })

  it('is told anew where the log reaches as far back as before', () => {
    const summaries: Summaries = new Map()
    told(log, summaries)
    const other = log.map((entry, at) => (at === 4 ? { ...entry, event: { Public: cast(1, 2) } } : entry))
    expect(told(other as LogEntry[], summaries)).toEqual(['Bo: cast Shock and Opt', 'You: −4 life'])
  })
})
