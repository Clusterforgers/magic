// Goal: the circle is read from the server's answers: the viewer first, everybody's numbers at once, at most twelve with the rest by name, a friend who hides in between left out, any other failure told; and the questions about rivals compare rates over enough games.
import { describe, expect, it, vi } from 'vitest'
import { StatsError } from '@/net/stats'
import type { StatsRival } from '@/protocol/generated'
import { fixtureApi, WIRE } from './dev/fixture'
import { deckName, evenShare, hunter, loadCircle, MAX_FRIENDS, target, topRival, toughest } from './model'

const rival = (user: string, over: Partial<StatsRival>): StatsRival => ({
  user,
  games: 10,
  wins: 0,
  losses: 0,
  damage_to: 0,
  damage_from: 0,
  attacks_to: 0,
  attacks_from: 0,
  knocked_out: 0,
  knocked_out_by: 0,
  ...over,
})
const withRivals = (...rivals: StatsRival[]) => ({ ...WIRE.empty, rivals })

describe('reading the circle', () => {
  it('holds everybody with the viewer first, the records and the last game', async () => {
    const circle = await loadCircle(fixtureApi())
    expect(circle.friends.map((friend) => [friend.user, friend.you])).toEqual([
      ['ada', true],
      ['bela', false],
      ['cleo', false],
      ['dario', false],
      ['enid', false],
      ['falk', false],
    ])
    expect(circle.records).toEqual(WIRE.circle.records)
    expect(circle.last?.game).toBe(WIRE.players.ada?.recent[0]?.game)
  })

  it('reads twelve and names the rest', async () => {
    const api = fixtureApi()
    const [first] = WIRE.circle.players
    const players = Array.from({ length: MAX_FRIENDS + 3 }, (_, index) => ({ ...first!, user: `p${index}` }))
    const player = vi.fn((user: string) => Promise.resolve({ ...WIRE.players.ada!, user }))
    const circle = await loadCircle({
      ...api,
      circle: () => Promise.resolve({ ...WIRE.circle, players }),
      player,
    })
    expect(player).toHaveBeenCalledTimes(MAX_FRIENDS)
    expect(circle.more.map((one) => one.user)).toEqual(['p12', 'p13', 'p14'])
  })

  it.each([
    [404, true],
    [500, false],
    [0, false],
  ])('a friend whose numbers answer %d', async (status, kept) => {
    const api = fixtureApi()
    const read = loadCircle({
      ...api,
      player: (user) => (user === 'cleo' ? Promise.reject(new StatsError('no', status)) : api.player(user)),
    })
    if (!kept) return expect(read).rejects.toMatchObject({ status })
    expect((await read).friends.map((friend) => friend.user)).not.toContain('cleo')
  })
})

describe('questions about rivals', () => {
  it('compares by the game, not in all', () => {
    const stats = withRivals(
      rival('often', { games: 30, losses: 9, damage_to: 90, damage_from: 60 }),
      rival('seldom', { games: 6, losses: 4, damage_to: 60, damage_from: 6 }),
    )
    expect(toughest(stats)?.user).toBe('seldom')
    expect(target(stats)?.user).toBe('seldom')
    expect(hunter(stats)?.user).toBe('often')
  })

  it('names nobody from too few games, or where there is nothing', () => {
    expect(toughest(withRivals(rival('once', { games: 2, losses: 2 })))).toBeNull()
    expect(toughest(withRivals(rival('never', {})))).toBeNull()
    expect(topRival(withRivals(), () => 1)).toBeNull()
  })
})

describe('a player’s own numbers', () => {
  it('counts an even share over tables of each size, a team as one', () => {
    const table = (games: number, places: number[], teams = false) => ({
      seats: 4,
      teams,
      games,
      wins: 0,
      places,
    })
    expect(evenShare({ ...WIRE.empty, tables: [table(8, [2, 2, 2, 2]), table(6, [3, 3], true)] })).toBe(5)
    expect(evenShare(WIRE.empty)).toBe(0)
  })

  it('names a deck by its commanders, else by its name, else not at all', () => {
    const deck = WIRE.players.ada!.decks[0]!
    expect(deckName(deck)).toBe('Krenko, Mob Boss')
    expect(deckName({ ...deck, commanders: [{ name: 'Tymna' }, { name: 'Thrasios' }] })).toBe(
      'Tymna and Thrasios',
    )
    expect(deckName({ ...deck, commanders: [], name: 'Burn' })).toBe('Burn')
    expect(deckName({ ...deck, commanders: [], name: undefined })).toBeNull()
  })
})
