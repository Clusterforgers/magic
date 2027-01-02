/** Goal: every seat has a name the moment the game begins: what the lookup has, else what the waiting room said last, else the seat's number; never nothing. */
import { describe, expect, it } from 'vitest'
import { named, seatName } from './useGameInfo'
import type { GameLookup } from './useGameInfo'

const lookup = (...names: string[]): GameLookup => ({
  game: {
    started: true,
    seats: names.map((name, seat) => ({ seat, name })),
    connected: [],
    ready: [],
  } as never,
  missing: false,
  failed: false,
})

describe('the name of a seat', () => {
  it.each([
    ['known to both', ['Ada', 'Bo'], [{ seat: 1, name: 'Old' }], 'Bo'],
    ['sat down after the last look', ['Ada', ''], [{ seat: 1, name: 'Bo' }], 'Bo'],
    ['nobody has named', ['Ada', ''], [{ seat: 1, name: '' }], 'Seat 2'],
    ['without a waiting room', ['Ada', ''], [], 'Seat 2'],
    ['the lookup lacks', ['Ada'], [], 'Seat 2'],
  ])('%s', (_, names, roster, name) => {
    expect(seatName(named(lookup(...names), roster), 1)).toBe(name)
  })

  it('leaves a lookup with every name as it is, and one without a game', () => {
    const whole = lookup('Ada', 'Bo')
    expect(named(whole, [{ seat: 0, name: 'Cy' }])).toBe(whole)
    const none: GameLookup = { game: null, missing: false, failed: false }
    expect(named(none, [])).toBe(none)
  })
})
