// Goal: the words of the games list are right for every age, every set of other players and every way a game can end or fail, whoever won (a team's win counts for each of its members) and however many seats there were.
import { describe, expect, it } from 'vitest'
import { listed } from '@/test-utils/accountsServer'
import {
  continueLabel,
  findGames,
  gamesText,
  joinNames,
  NO_REASON,
  othersText,
  playerLabel,
  removeLabel,
  resultText,
  STATUS_LABEL,
  turnsText,
  wonBy,
} from './format'

describe('joinNames', () => {
  it.each([
    [[], ''],
    [['Bo'], 'Bo'],
    [['Bo', 'Cy'], 'Bo and Cy'],
    [['Bo', 'Cy', 'Di'], 'Bo, Cy and Di'],
    [['a', 'b', 'c', 'd', 'e'], 'a, b, c, d and e'],
  ])('joins %j as %j', (names, text) => {
    expect(joinNames(names)).toBe(text)
  })
})

describe('the other players', () => {
  it('shows the username of an account and the seat name of a guest', () => {
    expect(playerLabel({ seat: 1, name: 'Player 2', user: 'bo' })).toBe('bo')
    expect(playerLabel({ seat: 1, name: 'Player 2', user: null })).toBe('Player 2')
  })

  it('lists them in seat order, accounts by username', () => {
    const game = listed({
      others: [
        { seat: 1, name: 'Player 2', user: 'bo' },
        { seat: 2, name: 'Cy', user: null },
        { seat: 3, name: 'Player 4', user: 'di' },
      ],
    })
    expect(othersText(game)).toBe('bo, Cy and di')
  })

  it.each([
    [[], ''],
    [[''], 'an open seat'],
    [['', ''], '2 open seats'],
    [['bo', ''], 'bo and an open seat'],
    [['', 'bo', ''], 'bo and 2 open seats'],
    [['bo', 'Cy', '', '', ''], 'bo, Cy and 3 open seats'],
  ])('names the seats nobody has taken as open: %j reads %j', (names, text) => {
    const others = names.map((name, index) => ({ seat: index + 1, name, user: null }))
    expect(othersText(listed({ others }))).toBe(text)
  })
})

describe('resultText', () => {
  const others = [
    { seat: 1, name: 'Player 2', user: 'bo' },
    { seat: 2, name: 'Cy', user: null },
  ]

  it.each([
    ['the user won', { seat: 0, result: { Winner: 0 } as const }, 'You won'],
    ['the user is not seat 0 and won', { seat: 2, result: { Winner: 2 } as const }, 'You won'],
    ['an account won', { seat: 0, result: { Winner: 1 } as const }, 'bo won'],
    ['a guest won', { seat: 0, result: { Winner: 2 } as const }, 'Cy won'],
    ['it was a draw', { seat: 0, result: 'Draw' as const }, 'Draw'],
    ['a team won', { seat: 0, result: { Team: 1 } as const }, 'Team 2 won'],
    ['the finished game has no result', { seat: 0, result: null }, 'Ended without a result'],
    [
      'the winner is a seat the list does not know',
      { seat: 0, result: { Winner: 7 } as const },
      'Seat 8 won',
    ],
  ])('says who won when %s', (_what, over, words) => {
    expect(resultText(listed({ status: 'finished', others, ...over }))).toBe(words)
  })

  describe('at a table with teams', () => {
    const teamed = [
      { seat: 1, name: 'Player 2', user: 'bo', team: 1 },
      { seat: 2, name: 'Cy', user: null, team: 0 },
      { seat: 3, name: 'Di', user: null, team: 1 },
    ]
    it.each([
      ['the user’s team won', 0, 0, 'Your team won'],
      ['the user’s team won without the user', 1, 1, 'Your team won'],
      ['the other team won', 0, 1, 'bo and Di won'],
      ['the other team of one won', 1, 0, 'Cy won'],
    ])('says %s', (_what, team, winner, words) => {
      const game = listed({ status: 'finished', seat: 0, team, others: teamed, result: { Team: winner } })
      expect(resultText(game)).toBe(words)
    })
  })

  it.each(['lobby', 'running'] as const)('says nothing for a game in the %s state', (status) => {
    expect(resultText(listed({ status, others }))).toBeNull()
  })

  it('gives a failed game its reason, and a plain sentence when the answer has none', () => {
    const reason = 'The deck of Cy has changed since this game was made, so it cannot continue.'
    expect(resultText(listed({ status: 'failed', others, reason }))).toBe(reason)
    expect(resultText(listed({ status: 'failed', others, reason: null }))).toBe(NO_REASON)
  })
})

describe('the state labels', () => {
  it('has a word for every state, Failed among them', () => {
    expect(STATUS_LABEL).toEqual({
      lobby: 'Lobby',
      running: 'Running',
      finished: 'Finished',
      failed: 'Failed',
    })
  })
})

describe('removeLabel', () => {
  it('names the other players, so the buttons of two games differ', () => {
    const bo = { seat: 1, name: 'Bo', user: null }
    expect(removeLabel(listed({ status: 'failed', others: [bo] }))).toBe('Remove your failed game with Bo')
    expect(removeLabel(listed({ status: 'failed', others: [] }))).toBe('Remove your failed game')
  })
})

describe('turnsText', () => {
  it.each([
    [1, '1 turn'],
    [2, '2 turns'],
    [39, '39 turns'],
  ])('%i is %s', (count, text) => {
    expect(turnsText(count)).toBe(text)
  })
})

describe('gamesText', () => {
  it.each([
    [0, 'No games'],
    [1, '1 game'],
    [2, '2 games'],
    [100, '100 games'],
  ])('counts %i as %j', (count, text) => {
    expect(gamesText(count)).toBe(text)
  })
})

describe('continueLabel', () => {
  it('names the other players, so the links of two games differ', () => {
    const bo = { seat: 1, name: 'Bo', user: null }
    const cy = { seat: 2, name: 'Cy', user: 'cy' }
    expect(continueLabel(listed({ others: [bo] }))).toBe('Continue your game with Bo')
    expect(continueLabel(listed({ others: [bo, cy] }))).toBe('Continue your game with Bo and cy')
  })

  it('names the own deck, so two games against the same players differ', () => {
    const bo = { seat: 1, name: 'Bo', user: null }
    expect(continueLabel(listed({ others: [bo], deck: 'Elves' }))).toBe(
      'Continue your game with Bo, playing Elves',
    )
  })

  it('does not name nobody', () => {
    expect(continueLabel(listed({ others: [] }))).toBe('Continue your game')
  })
})

describe('findGames', () => {
  const others = (name: string) => [{ seat: 1, name, user: null }]
  const GAMES = [
    listed({ game: 'a', status: 'finished', seat: 0, others: others('Bo'), result: { Winner: 0 } }),
    listed({ game: 'b', status: 'finished', seat: 0, others: others('Bo'), result: { Winner: 1 } }),
    listed({ game: 'c', status: 'running', seat: 0, others: others('Cyra'), deck: 'Krenko' }),
  ]
  it.each([
    ['', ['a', 'b', 'c']],
    ['bo', ['a', 'b']],
    ['BO  you won', ['a']],
    ['running', ['c']],
    ['krenko cyra', ['c']],
    ['nobody', []],
  ])('%j finds %j', (query, found) => {
    expect(findGames(GAMES, query).map((game) => game.game)).toEqual(found)
  })
})

describe('wonBy', () => {
  it.each([
    ['the seat won', { result: { Winner: 0 } }, true],
    ['another seat won', { result: { Winner: 1 } }, false],
    ['the team won', { result: { Team: 1 }, team: 1 }, true],
    ['the other team won', { result: { Team: 0 }, team: 1 }, false],
    ['a draw', { result: 'Draw' as const }, false],
    ['no result', { result: null }, false],
  ])('%s', (_, over, won) => {
    expect(wonBy(listed({ status: 'finished', seat: 0, ...over }))).toBe(won)
    expect(wonBy(listed({ status: 'running', seat: 0, ...over }))).toBe(false)
  })
})
