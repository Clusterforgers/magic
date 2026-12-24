// Goal: /dev/deal reads its flow and seat from the address whatever it holds, opens the seat asked for, the first when there is none, and says what the server refused.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { parseDevDealSearch } from './dealSearch'
import { dealTable, linkOf } from './dealTable'

afterEach(() => vi.unstubAllGlobals())

describe('the address', () => {
  it.each([
    [{}, { seat: 0 }],
    [
      { flow: 'fireball', seat: 1 },
      { flow: 'fireball', seat: 1 },
    ],
    [{ flow: '', seat: 'x' }, { seat: 0 }],
    [{ flow: 3, seat: -1 }, { seat: 0 }],
  ])('reads %o as %o', (search, read) => expect(parseDevDealSearch(search)).toEqual(read))
})

describe('the link', () => {
  const dealt = {
    game: 'g',
    seats: [
      { seat: 0, token: 'a' },
      { seat: 1, token: 'b' },
    ],
  }
  it.each([
    [0, '/game/g#seat=0&token=a'],
    [1, '/game/g#seat=1&token=b'],
    [7, '/game/g#seat=0&token=a'],
  ])('opens seat %i at %s', (seat, link) => expect(linkOf(dealt, seat)).toBe(link))
})

describe('a deal', () => {
  it('says why the server refused', async () => {
    vi.stubGlobal('fetch', () =>
      Promise.resolve(new Response(JSON.stringify({ error: 'no card named "X"' }), { status: 400 })),
    )
    await expect(dealTable({ flow: 'x' })).rejects.toThrow('no card named "X"')
  })
  it('says that no server answers', async () => {
    vi.stubGlobal('fetch', () => Promise.resolve(new Response('', { status: 502 })))
    await expect(dealTable({})).rejects.toThrow('does not answer (502)')
  })
})
