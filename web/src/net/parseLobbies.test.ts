// Goal: every answer of the game browser endpoints is read down to its leaves: a good body gives exactly its documented fields, and a missing, mistyped or impossible field gives null instead of a half-typed value.
import { describe, expect, it } from 'vitest'
import {
  isVisibility,
  readHostInvites,
  readJoined,
  readLobbyGame,
  readLobbyList,
  readVisibility,
} from './parseLobbies'

const row = {
  game: '6f1e0c1a-3b1f-4d9e-8a3e-0d3c2d1b7a55',
  host: 'Ann',
  format: 'normal',
  manual_play: false,
  filled: 1,
  total: 4,
  created_at: '2026-10-19T12:30:00Z',
  age_secs: 125,
}

describe('readLobbyGame', () => {
  it('reads a row and keeps only its documented fields', () => {
    expect(readLobbyGame({ ...row, token: 'secret', code: 'ABCD2345', later: true })).toEqual(row)
  })

  it.each<[string, number, number]>([
    ['an empty lobby of the host alone', 1, 2],
    ['a full lobby', 4, 4],
    ['twelve seats', 7, 12],
    ['no seat counted', 0, 3],
  ])('reads %s', (_what, filled, total) => {
    expect(readLobbyGame({ ...row, filled, total })).toEqual({ ...row, filled, total })
  })

  it('reads a running game as running and a row without the flag as a lobby, and refuses a flag that is not one', () => {
    expect(readLobbyGame({ ...row, running: true })).toEqual({ ...row, running: true })
    expect(readLobbyGame({ ...row, running: false })).toEqual(row)
    expect(readLobbyGame({ ...row, running: 'yes' })).toBeNull()
  })

  it("reads the visitor's own seat, a row without the flag as somebody else's, and refuses a flag that is not one", () => {
    expect(readLobbyGame({ ...row, seated: true })).toEqual({ ...row, seated: true })
    expect(readLobbyGame({ ...row, seated: false })).toEqual(row)
    expect(readLobbyGame({ ...row, seated: 1 })).toBeNull()
  })

  it.each<[string, unknown, unknown]>([
    ['left out', undefined, undefined],
    ['empty', [], undefined],
    [
      'one with its printing',
      [{ seat: 0, name: 'Atraxa', identity: { oracle_id: 'o-1', printing_id: 'p-1' } }],
      [{ seat: 0, name: 'Atraxa', identity: { oracle_id: 'o-1', printing_id: 'p-1' } }],
    ],
    [
      'partners, one unknown, extras dropped',
      [
        { seat: 1, name: 'Tymna', identity: { oracle_id: 'o-2', art: 'x' } },
        { seat: 1, name: 'Thrasios', later: 1 },
      ],
      [
        { seat: 1, name: 'Tymna', identity: { oracle_id: 'o-2' } },
        { seat: 1, name: 'Thrasios' },
      ],
    ],
  ])('reads the commanders when %s', (_, commanders, expected) => {
    const read = readLobbyGame({ ...row, commanders })
    expect(read).toEqual(expected === undefined ? row : { ...row, commanders: expected })
  })

  it.each<[string, unknown]>([
    ['not a list', { seat: 0 }],
    ['a seat that is no count', [{ seat: -1, name: 'A' }]],
    ['no name', [{ seat: 0 }]],
    ['an identity without an oracle id', [{ seat: 0, name: 'A', identity: { printing_id: 'p' } }]],
    ['a printing that is no text', [{ seat: 0, name: 'A', identity: { oracle_id: 'o', printing_id: 3 } }]],
  ])('is null for commanders with %s', (_, commanders) => {
    expect(readLobbyGame({ ...row, commanders })).toBeNull()
  })

  it.each([true, false])('reads the flag of a table that plays by hand: %s', (manual_play) => {
    expect(readLobbyGame({ ...row, manual_play })).toEqual({ ...row, manual_play })
  })

  it.each(Object.keys(row))('is null without %s', (key) => {
    const { [key]: _gone, ...rest } = row as Record<string, unknown>
    expect(readLobbyGame(rest)).toBeNull()
  })

  it.each<[string, Record<string, unknown>]>([
    ['game is a number', { game: 7 }],
    ['host is null', { host: null }],
    ['format is a list', { format: ['normal'] }],
    ['filled is text', { filled: '1' }],
    ['filled is negative', { filled: -1 }],
    ['filled is a fraction', { filled: 1.5 }],
    ['total is infinite', { total: Infinity }],
    ['total is not a number', { total: Number.NaN }],
    ['age is negative', { age_secs: -3 }],
    ['age is a fraction', { age_secs: 1.25 }],
    ['age is text', { age_secs: '125' }],
    ['manual_play is text', { manual_play: 'yes' }],
    ['manual_play is null', { manual_play: null }],
    ['more seats are filled than there are', { filled: 5, total: 4 }],
    ['the stamp has no time', { created_at: '2026-10-19' }],
    ['the stamp has an offset', { created_at: '2026-10-19T12:30:00+02:00' }],
    ['the stamp has fractions of a second', { created_at: '2026-10-19T12:30:00.000Z' }],
    ['the stamp is lower case', { created_at: '2026-10-19t12:30:00z' }],
    ['the stamp is a number', { created_at: 1_760_877_000 }],
  ])('is null when %s', (_what, change) => {
    expect(readLobbyGame({ ...row, ...change })).toBeNull()
  })

  it.each<[string, unknown]>([
    ['null', null],
    ['a list', [row]],
    ['text', 'row'],
    ['a number', 7],
  ])('is null for %s', (_what, value) => {
    expect(readLobbyGame(value)).toBeNull()
  })
})

describe('readLobbyList', () => {
  it('reads the rows in the order they came', () => {
    const second = { ...row, game: 'g-2', host: 'Bo', age_secs: 10 }
    expect(readLobbyList({ games: [row, second] })).toEqual([row, second])
  })

  it('reads an empty list', () => {
    expect(readLobbyList({ games: [] })).toEqual([])
  })

  it('reads fifty rows', () => {
    const many = Array.from({ length: 50 }, (_, n) => ({ ...row, game: `g-${n}` }))
    expect(readLobbyList({ games: many })).toHaveLength(50)
  })

  it('is null when a single row is unreadable, rather than a shorter list', () => {
    expect(readLobbyList({ games: [row, { ...row, filled: 9 }, row] })).toBeNull()
    expect(readLobbyList({ games: [row, null] })).toBeNull()
  })

  it.each<[string, unknown]>([
    ['a bare list', [row]],
    ['no games', {}],
    ['games as an object', { games: { 0: row } }],
    ['games as null', { games: null }],
    ['null', null],
    ['text', 'games'],
  ])('is null for %s', (_what, body) => {
    expect(readLobbyList(body)).toBeNull()
  })
})

describe('readHostInvites', () => {
  const seat = { seat: 1, name: 'Bo', token: 't1' }

  it.each([
    { code: 'K7M29QXA', seats: [] },
    { code: null, seats: [seat] },
    { code: 'K7M29QXA', seats: [seat, { ...seat, seat: 2 }] },
  ])('reads %j', (body) => {
    expect(readHostInvites(body)).toEqual(body)
  })

  it.each([
    ['no code', { seats: [] }],
    ['an empty code', { code: '', seats: [] }],
    ['a number for a code', { code: 7, seats: [] }],
    ['no seats', { code: null }],
    ['a seat without a token', { code: null, seats: [{ seat: 1, name: 'Bo' }] }],
    ['an empty token', { code: null, seats: [{ ...seat, token: '' }] }],
    ['a seat that is no number', { code: null, seats: [{ ...seat, seat: '1' }] }],
    ['nothing', null],
  ])('is null for %s', (_, body) => {
    expect(readHostInvites(body)).toBeNull()
  })
})

describe('readJoined', () => {
  const game = '6f1e0c1a-3b1f-4d9e-8a3e-0d3c2d1b7a55'

  it('reads the game, the seat and its token', () => {
    expect(readJoined({ game, seat: 2, token: 'abc' })).toEqual({ game, seat: 2, token: 'abc' })
  })

  it('reads a null token, which is how an account that already held a seat is told', () => {
    expect(readJoined({ game, seat: 0, token: null })).toEqual({ game, seat: 0, token: null })
  })

  it('drops fields it does not know', () => {
    expect(readJoined({ game, seat: 1, token: 't', code: 'ABCD2345' })).toEqual({
      game,
      seat: 1,
      token: 't',
    })
  })

  it.each<[string, unknown]>([
    ['no game', { seat: 1, token: 't' }],
    ['an empty game', { game: '', seat: 1, token: 't' }],
    ['a numeric game', { game: 7, seat: 1, token: 't' }],
    ['a null game', { game: null, seat: 1, token: 't' }],
    ['no token key at all', { game, seat: 1 }],
    ['a numeric token', { game, seat: 1, token: 5 }],
    ['a list as the token', { game, seat: 1, token: ['t'] }],
    ['no seat', { game, token: 't' }],
    ['a negative seat', { game, seat: -1, token: 't' }],
    ['a fractional seat', { game, seat: 0.5, token: 't' }],
    ['a text seat', { game, seat: '1', token: 't' }],
    ['null', null],
    ['a list', [game, 1, 't']],
  ])('is null for %s', (_what, body) => {
    expect(readJoined(body)).toBeNull()
  })
})

describe('visibility', () => {
  it.each(['public', 'invite'])('knows %s', (word) => {
    expect(isVisibility(word)).toBe(true)
    expect(readVisibility({ visibility: word })).toBe(word)
  })

  it.each<[string, unknown]>([
    ['another case', 'Public'],
    ['another word', 'private'],
    ['an empty word', ''],
    ['a number', 1],
    ['null', null],
    ['undefined', undefined],
    ['an inherited name', 'constructor'],
    ['a prototype key', '__proto__'],
  ])('does not know %s', (_what, value) => {
    expect(isVisibility(value)).toBe(false)
    expect(readVisibility({ visibility: value })).toBeNull()
  })

  it('needs a body with the field', () => {
    expect(readVisibility({})).toBeNull()
    expect(readVisibility(null)).toBeNull()
    expect(readVisibility('public')).toBeNull()
  })
})
