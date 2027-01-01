/** Goal: a guest's seats are kept with the one opened last first, one per game, with the join code they were taken with and no more than six; a seat of a game that is gone, one older than two days and a store that holds something else or refuses give nothing and throw nothing. */
import { afterEach, describe, expect, it } from 'vitest'
import { forgetSeat, KEPT_MS, keepSeat, keptSeatFor, keptSeatOf, keptSeats, moveSeat } from './keptSeats'

afterEach(() => localStorage.clear())

const games = () => keptSeats().map((seat) => seat.game)
const seat = (game: string, code?: string) => ({
  game,
  seat: 1,
  token: `t-${game}`,
  ...(code === undefined ? {} : { code }),
})

describe('kept seats', () => {
  it('stand with the last one opened first, once per game, and keep their code', () => {
    keepSeat(seat('a', 'CODEA'))
    keepSeat(seat('b'))
    keepSeat({ ...seat('a'), token: 'new' })
    expect(games()).toEqual(['a', 'b'])
    expect(keptSeatFor('CODEA')).toMatchObject({ game: 'a', token: 'new', seat: 1 })
    expect(keptSeatOf('b')?.token).toBe('t-b')
    expect([keptSeatFor('CODEB'), keptSeatOf('c')]).toEqual([null, null])
  })

  it('move to the next table with the code they came by, and nothing moves that was not kept', () => {
    keepSeat(seat('a', 'CODEA'))
    moveSeat('a', { game: 'b', seat: 2, token: 'same' })
    moveSeat('never', { game: 'c', seat: 2, token: 'same' })
    expect(games()).toEqual(['b'])
    expect(keptSeatFor('CODEA')).toMatchObject({ game: 'b', seat: 2, token: 'same' })
  })

  it('are six at the most, and a game that is gone leaves', () => {
    for (const game of 'abcdefgh') keepSeat(seat(game))
    expect(games()).toEqual([...'hgfedc'])
    forgetSeat('f')
    forgetSeat('never')
    expect(games()).toEqual([...'hgedc'])
  })

  it.each([
    [KEPT_MS - 1, 1],
    [KEPT_MS, 0],
  ])('opened %d ms ago: %d kept', (age, left) => {
    keepSeat(seat('a'), 1000)
    expect(keptSeats(1000 + age)).toHaveLength(left)
  })

  it.each(['', '{', 'null', '[{"game":"a"}]', '{"a":1}'])('read %j as none', (text) => {
    localStorage.setItem('magic.seats', text)
    expect(keptSeats()).toEqual([])
    keepSeat(seat('a'))
    expect(games()).toEqual(['a'])
  })

  it('do without a store that refuses', () => {
    const refuses = {
      getItem: () => {
        throw new Error('blocked')
      },
      setItem: () => {
        throw new Error('full')
      },
    }
    expect(() => keepSeat(seat('a'), 1, refuses)).not.toThrow()
    expect(keptSeats(1, refuses)).toEqual([])
    expect(() => forgetSeat('a', refuses)).not.toThrow()
  })
})
