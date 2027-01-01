// Goal: every kind of moment has a sentence a friend would say, with the names, the amount and the short card it has and none it lacks; an address holds a place and gives it back, leaves out what makes no sense, and finds the moment a record names even where it is told as a loss or the end.
import { describe, expect, it } from 'vitest'
import type { ReplayMoment } from '@/protocol/generated'
import { shortCard } from '@/lib/shortCard'
import { isKnownKind } from './momentKinds'
import { MOMENT_ICON, momentText } from './momentWords'
import { askedMoment, momentSearch, parseReplaySearch, replayPath } from './place'

const NAMES = ['Ada', 'Bo', 'Cy']
const moment = (part: Partial<ReplayMoment>): ReplayMoment => ({
  kind: 'BigHit',
  from: 4,
  to: 6,
  seat: 1,
  against: null,
  amount: null,
  card: null,
  on: null,
  weight: 50,
  ...part,
})
const words = (part: Partial<ReplayMoment>, winner: string | null = 'Bo', draw = false): string =>
  momentText(moment(part), {
    seat: (seat) => NAMES[seat] ?? '',
    winner,
    result: draw ? 'Draw' : { Winner: 1 },
  })

describe('momentText', () => {
  it.each<[Partial<ReplayMoment>, string]>([
    [{ against: 0, amount: 47, card: 'Craterhoof Behemoth' }, 'Bo’s Craterhoof Behemoth hits Ada for 47'],
    [{ against: 0, amount: 9 }, 'Bo hits Ada for 9'],
    [
      { against: 0, amount: 6, card: 'Goblin Piker', others: true },
      'Bo’s Goblin Piker and others hit Ada for 6',
    ],
    [
      { kind: 'Knockout', against: 0, amount: 6, card: 'Goblin Piker', others: true },
      'Bo’s Goblin Piker and others knock out Ada',
    ],
    [
      { kind: 'End', amount: 6, card: 'Goblin Piker', others: true },
      'Bo wins with Goblin Piker and others for 6',
    ],
    [{ amount: 30, card: 'Gary, the Grey // Gary' }, 'Bo’s Gary hits the table for 30'],
    [{ kind: 'CloseCall', seat: 2, amount: 1 }, 'Cy lives at 1'],
    [{ kind: 'Comeback', amount: 2 }, 'Bo is back from 2 life'],
    [{ kind: 'Knockout', against: 2 }, 'Bo knocks out Cy'],
    [{ kind: 'Knockout', seat: 2 }, 'Cy is out of the game'],
    [{ kind: 'BoardWipe', amount: 8, card: 'Damnation' }, 'Bo’s Damnation sweeps the table: 8 gone'],
    [{ kind: 'BoardWipe', against: 0, amount: 3 }, 'Bo sweeps Ada’s board: 3 gone'],
    [{ kind: 'SpellStorm', amount: 7 }, 'Bo casts 7 spells in one turn'],
    [
      { kind: 'Swarm', amount: 12, card: 'Avenger of Zendikar' },
      'Bo’s Avenger of Zendikar brings 12 creatures at once',
    ],
    [{ kind: 'BigDraw', amount: 7 }, 'Bo draws 7 cards'],
    [{ kind: 'Denied', against: 0, card: 'Negate', on: 'Damnation' }, 'Bo’s Negate counters Ada’s Damnation'],
    [{ kind: 'Denied' }, 'Bo counters spell'],
    [{ kind: 'Theft', against: 2, on: 'Sol Ring' }, 'Bo takes Cy’s Sol Ring'],
    [{ kind: 'Commander', card: 'Atraxa, Praetors’ Voice' }, 'Bo’s Atraxa arrives'],
    [{ kind: 'Commander' }, 'Bo’s commander arrives'],
    [{ kind: 'End' }, 'Bo wins the game'],
    [{ kind: 'End', amount: 12, card: 'Hill Giant' }, 'Bo wins with Hill Giant for 12'],
    [{ kind: 'End', amount: 12 }, 'Bo wins with a hit for 12'],
  ])('%j reads "%s"', (part, text) => {
    expect(words(part)).toBe(text)
  })

  it('names a team that wins, and nobody for a draw', () => {
    expect(words({ kind: 'End' }, 'Ada and Bo')).toBe('Ada and Bo win the game')
    expect(words({ kind: 'End', amount: 5, card: 'Hill Giant' }, 'Ada and Bo')).toBe(
      'Ada and Bo win with Bo’s Hill Giant for 5',
    )
    expect(words({ kind: 'End' }, null, true)).toBe('The game ends in a draw')
  })

  it('has a picture for every kind it knows and knows no other', () => {
    for (const kind of Object.keys(MOMENT_ICON)) expect(isKnownKind(kind)).toBe(true)
    for (const kind of ['toString', 'Miracle', '']) expect(isKnownKind(kind)).toBe(false)
  })

  it.each([
    ['Hill Giant', 'Hill Giant'],
    ['Atraxa, Praetors’ Voice', 'Atraxa'],
    ['Fire // Ice', 'Fire'],
    [', odd', ', odd'],
  ])('shortens %s to %s', (card, short) => expect(shortCard(card)).toBe(short))
})

describe('the address of a place', () => {
  it.each([
    [{}, '/replay/g1'],
    [{ step: 12, seat: 0 }, '/replay/g1?step=12&seat=0'],
    [{ step: 3, seat: 'table' as const }, '/replay/g1?step=3&seat=table'],
    [{ seat: 2, play: 'highlights' as const }, '/replay/g1?seat=2&play=highlights'],
    [momentSearch({ to: 41 }, 1), '/replay/g1?step=42&seat=1&play=moment'],
    [{ moment: 'BigHit' as const, by: 'Ann & Bo' }, '/replay/g1?moment=BigHit&by=Ann%20%26%20Bo'],
  ])('%j is %s and reads back the same', (place, path) => {
    expect(replayPath('g1', place)).toBe(path)
    const query = new URL(path, 'http://test.invalid').searchParams
    expect(parseReplaySearch(Object.fromEntries(query))).toEqual(place)
  })

  it.each([
    { step: 0, seat: -1 },
    { step: '1.5', seat: 'two' },
    { step: '', seat: null, play: 'all', moment: 'constructor', by: {} },
  ])('leaves out %j', (search) => expect(parseReplaySearch(search)).toEqual({}))

  it('finds the moment a record names', () => {
    const small = moment({ amount: 8, to: 6 })
    const great = moment({ amount: 20, to: 30 })
    const last = moment({ kind: 'End', amount: 40, to: 60, seat: 0 })
    const all = [small, great, last]
    expect(askedMoment(all, NAMES, { moment: 'BigHit', by: 'bo' })).toBe(great)
    expect(askedMoment(all, NAMES, { moment: 'BigHit' })).toBe(last)
    expect(askedMoment(all, NAMES, { moment: 'BigHit', by: 'Cy' })).toBeUndefined()
    expect(askedMoment(all, NAMES, { moment: 'CloseCall', by: 'Bo' })).toBeUndefined()
    expect(askedMoment(all, NAMES, { moment: 'BigHit', by: 'renamed' })).toBe(last)
    expect(askedMoment(all, NAMES, { moment: 'Theft' })).toBeUndefined()
    expect(askedMoment(all, NAMES, { step: 3 })).toBeUndefined()
  })
})
