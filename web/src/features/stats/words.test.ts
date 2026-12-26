// Goal: the words of the stats pages: rates and shares as people say them, every record of the server with a title, a number and a line, every style with two poles that both read as a choice, a value and its sureness in words, places with their endings, who goes for whom only past an even share, and where the replay of a record opens.
import { describe, expect, it } from 'vitest'
import type { StatsBetween } from '@/protocol/generated'
import { WIRE } from './dev/fixture'
import { isKnownStyle, placeText as sideText, sideOf, STYLES, sureText } from './styles'
import { aimText, placeText, winsText } from './VersusPage'
import { isKnownRecord, lettersOf, momentOf, ofGames, rateText, RECORDS, recordText } from './words'

describe('numbers in words', () => {
  it.each([
    [0, '0'],
    [0.04, '0'],
    [0.5, '0.5'],
    [4, '4'],
    [4.26, '4.3'],
    [9.94, '9.9'],
    [9.96, '10'],
    [31.4, '31'],
  ])('%d a game reads %s', (rate, text) => expect(rateText(rate)).toBe(text))

  it.each([
    [1, 'st'],
    [2, 'nd'],
    [3, 'rd'],
    [4, 'th'],
    [11, 'th'],
    [12, 'th'],
    [21, 'st'],
  ])('place %d ends in %s', (place, end) => expect(placeText(place)).toBe(`${place}${end}`))

  it('says a share as games, and colours as letters in their order', () => {
    expect(ofGames(2, 3)).toBe('2 of 3 games')
    expect(ofGames(0, 1)).toBe('0 of 1 game')
    expect(lettersOf(['White', 'Blue', 'Black', 'Red', 'Green'])).toBe('WUBRG')
  })
})

describe('records', () => {
  it('has words for each one the server sends', () => {
    for (const record of WIRE.circle.records) {
      expect(isKnownRecord(record), record.key).toBe(true)
      expect(recordText(record)).toContain(String(record.value))
    }
  })

  it.each(Object.entries(RECORDS))('%s says one and many', (_, words) => {
    for (const value of [1, 12]) {
      expect(words.text(value)).toContain(String(value))
      expect(words.line(value)).toMatch(/^[A-Z].*\.$/)
    }
    expect(words.text(1)).not.toMatch(/\b1 (turns|creatures|tokens|cards|wins)\b/)
  })

  it.each([
    ['biggest_hit', { moment: 'BigHit', by: 'Bo' }],
    ['lowest_life_won', { moment: 'CloseCall', by: 'Bo' }],
    ['most_knock_outs', { moment: 'Knockout', by: 'Bo' }],
    ['fastest_win', { moment: 'End', by: 'Bo' }],
    ['most_mana', {}],
    ['longest_game', {}],
  ] as const)('%s opens the replay at %j', (key, place) =>
    expect(momentOf({ key, holder: 'Bo' })).toEqual(place),
  )

  it('leaves out a record a newer server sends', () => {
    expect(isKnownRecord({ ...WIRE.circle.records[0]!, key: 'most_hats' as never })).toBe(false)
  })

  it.each([
    [1, true],
    [10, true],
    [11, false],
    [40, false],
  ])('a win after falling to %i life is a close call: %s', (value, told) => {
    expect(isKnownRecord({ ...WIRE.circle.records[0]!, key: 'lowest_life_won', value })).toBe(told)
  })
})

describe('styles', () => {
  it('has two poles for each axis of the fixture', () => {
    for (const stats of Object.values(WIRE.players))
      for (const axis of stats.style.axes) expect(isKnownStyle(axis), axis.key).toBe(true)
  })

  it.each(Object.entries(STYLES))('%s names no worse end', (_, { left, right }) => {
    expect(left).not.toBe(right)
    expect(`${left} ${right}`).not.toMatch(/\b(bad|weak|slow|never|only|too)\b/i)
  })

  it.each([
    [-100, -1, 'Clearly: Keeps creatures home'],
    [-20, -1, 'A little: Keeps creatures home'],
    [0, 0, 'In the middle'],
    [14, 0, 'In the middle'],
    [15, 1, 'A little: Attacks'],
    [80, 1, 'Clearly: Attacks'],
  ])('a value of %d', (value, side, text) => {
    expect(sideOf(value)).toBe(side)
    expect(sideText({ key: 'attack', value, sure: 90, games: 30 })).toBe(text)
  })

  it.each([
    [90, 'Sure, 12 games'],
    [50, 'Fairly sure, 12 games'],
    [10, 'A first guess, 12 games'],
  ])('sure %d', (sure, text) => expect(sureText({ key: 'attack', value: 40, sure, games: 12 })).toBe(text))
})

it('says that a player in the middle is there, however sure a side would be', () => {
  expect(sureText({ key: 'attack', value: 4, sure: 3, games: 40 })).toBe('In the middle, 40 games')
})

describe('two against each other', () => {
  const [left, right] = WIRE.between['ada/bela']!.sides
  it.each([
    [
      'far past an even share',
      { attacks: 190, attacks_even: 100, attacks_all: 372 },
      /goes for bela: 190 of 372/,
    ],
    ['about even', { attacks: 110, attacks_even: 100, attacks_all: 300 }, null],
    ['too few to tell', { attacks: 6, attacks_even: 2, attacks_all: 8 }, null],
  ])('attacks %s', (_, numbers, text) => {
    const said = aimText({ ...left, ...numbers }, 'bela')
    if (text === null) expect(said).toBeNull()
    else expect(said).toMatch(text)
  })

  it.each([
    [{ neither: 0, allied: 0 }, '9 games together: ada won 5, bela won 4.'],
    [{ neither: 2, allied: 0 }, '9 games together: ada won 5, bela won 4, neither won 2.'],
    [
      { neither: 0, allied: 3 },
      '9 games together: ada won 5, bela won 4. In 3 of them they were on one team.',
    ],
  ])('counts the games of both %o', (over, text) => {
    const between: StatsBetween = {
      ...WIRE.between['ada/bela']!,
      games: 9,
      sides: [
        { ...left, wins: 5 },
        { ...right, wins: 4 },
      ],
      ...over,
    }
    expect(winsText(between)).toBe(text)
  })
})
