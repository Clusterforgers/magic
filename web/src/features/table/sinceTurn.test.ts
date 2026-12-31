/** Goal: under the head of a turn of the viewer the log says what each other seat cast and attacked the viewer with since the viewer's last turn, who is out, and what the viewer lost, equal names counted and long lists cut to a number; it starts after the viewer's own turn, tells only public events, stays away in the first turn and for a spectator, and says so when nothing happened. */
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { DamageForm, Event, ObjectId } from '@/protocol/generated'
import { foldLog } from './logFold'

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
const life = (player: number, amount: number): Event =>
  amount < 0 ? { LifeLost: { player, amount: -amount } } : { LifeGained: { player, amount } }
const hurt = (player: number, amount: number, form?: DamageForm): Event => ({
  DamageDealt: { source: 3, target: { Player: player }, amount, ...(form === undefined ? {} : { form }) },
})

/** The summary under the last turn head of a log of `events`. */
function summary(events: readonly Event[], viewer: number | null = 0, first = 0): string[] {
  const log = events.map(
    (event, index): LogEntry => ({ seq: first + index, event: { Public: event } }) as LogEntry,
  )
  const lines = foldLog(
    log,
    {
      seat: (seat) => seats[seat] ?? '?',
      card: (id) => CARDS[id] ?? 'a card',
      owner: (id) => (MINE.has(id) ? 0 : 1),
    },
    { seats: [0, 1, 2, 3], viewer },
  )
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
