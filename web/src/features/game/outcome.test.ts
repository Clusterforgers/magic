// Goal: the words for a finished game say by whom and by what each player fell where that is known and are right for every way a seat can lose and every point of view: the winner, the loser, a draw, a game seen without a view, and a team's win for its members, its opponents and onlookers; and the kind of ending, a win, a loss, a draw or a concession, is read from the losses of the seats that are out.
import { describe, expect, it } from 'vitest'
import type { Fall, GameResult, LossReason, PlayerView, Teams } from '@/protocol/generated'
import { clone } from '@/test-utils/batches'
import { lateJoin } from '@/test-utils/transcripts'
import { speak, voiced } from '@/features/table/speech'
import { describeLoss, lossNote, describeResult, endKind, seatOutcomes } from './outcome'
import type { EndKind } from './outcome'

const name = (seat: number): string => ['Ana', 'Bo', 'Cy', 'Di'][seat] ?? `Seat ${seat + 1}`

const GIANT: Teams = { mode: 'two_headed_giant', seats: [0, 0, 1, 1] }
const ALTERNATE: Teams = { mode: 'teams', seats: [0, 1, 0, 1] }

const base = lateJoin.expected.players[0]
if (base === undefined) throw new Error('the fixture has no players')

/** Players from the fixture with the given losses, by seat. */
const players = (...lost: (LossReason | null)[]): PlayerView[] =>
  lost.map((reason, seat) => ({ ...clone(base), seat, lost: reason, life: reason === null ? 20 : 0 }))

describe('describeLoss', () => {
  it.each<[LossReason, string]>([
    ['ZeroLife', 'ran out of life'],
    ['EmptyLibrary', 'had to draw from an empty library'],
    ['Poison', 'had too many poison counters'],
    ['Conceded', 'conceded'],
    ['OpponentReachedLife', 'lost to a player at the winning life total'],
    ['CommanderDamage', 'lost to commander damage'],
    ['LeaderFell', 'fell with their leader'],
    [{ Format: 'commander damage' }, 'lost: commander damage'],
  ])('puts %j as "%s"', (reason, words) => {
    expect(describeLoss(reason)).toBe(words)
  })
})

describe('by whom and by what', () => {
  const words = (fall: Fall, seat = 1, me: number | null = null): string =>
    speak(describeLoss('ZeroLife', fall, { seat, name: voiced(name, me) }))
  it.each<[Fall, string]>([
    [{ how: 'Attack', by: 2, amount: 24 }, "fell to Cy's attack for 24"],
    [
      { how: 'Attack', by: 2, amount: 12, card: 'Ghalta, Primal Hunger' },
      "fell to Cy's attack with Ghalta for 12",
    ],
    [{ how: 'Effect', by: 0, amount: 7, card: 'Fireball' }, "fell to Ana's Fireball for 7"],
    [{ how: 'Effect', by: 1, amount: 2, card: 'Char' }, 'fell to their own Char for 2'],
    [{ how: 'Effect', by: 2, amount: 0, card: 'Door to Nothingness' }, "lost to Cy's Door to Nothingness"],
    [{ how: 'Effect', by: 2, amount: 3 }, 'ran out of life'],
    [
      { how: 'Commander', by: 2, amount: 21, card: 'Ghalta, Primal Hunger' },
      "fell to 21 damage from Cy's commander Ghalta",
    ],
    [
      { how: 'Poison', by: 2, amount: 10, card: 'Blighted Agent' },
      "fell to 10 poison counters, the last from Cy's Blighted Agent",
    ],
    [{ how: 'Payment', by: 1, amount: 3 }, 'paid their last 3 life'],
  ])('%j reads "%s"', (fall, said) => {
    expect(words(fall)).toBe(said)
  })

  it('reads from the side of the viewer, whoever fell', () => {
    expect(words({ how: 'Attack', by: 0, amount: 5 }, 1, 0)).toBe('fell to your attack for 5')
    expect(words({ how: 'Effect', by: 0, amount: 2, card: 'Char' }, 0, 0)).toBe('fell to your own Char for 2')
    expect(words({ how: 'Payment', by: 0, amount: 1 }, 0, 0)).toBe('paid your last 1 life')
  })

  it('tells the end of a long game by the last to fall and by your own fall', () => {
    const attack = (by: number, amount: number): Fall => ({ how: 'Attack', by, amount })
    const table = players('ZeroLife', 'Conceded', 'ZeroLife', null).map((player, seat) => ({
      ...player,
      ...[
        { lost_turn: 20, fall: attack(2, 9) },
        { lost_turn: 12 },
        { lost_turn: 41, fall: attack(3, 24) },
        {},
      ][seat],
    }))
    const result: GameResult = { Winner: 3 }
    expect(describeResult(result, 3, name, table)).toEqual({
      headline: 'You won',
      detail: 'Cy fell to your attack for 24.',
    })
    expect(describeResult(result, 0, name, table).detail).toBe(
      "Di won. You fell to Cy's attack for 9 and Cy fell to Di's attack for 24.",
    )
    expect(seatOutcomes(result, 0, name, table).map((entry) => entry.status)).toEqual([
      "Fell to Cy's attack for 9",
      'Conceded',
      "Fell to Di's attack for 24",
      'Winner',
    ])
  })
})

describe('describeResult', () => {
  const cases: [string, GameResult, number | null, (LossReason | null)[], string, string | null][] = [
    ['the winner, the other conceded', { Winner: 0 }, 0, [null, 'Conceded'], 'You won', 'Bo conceded.'],
    [
      'the winner, the other ran out of life',
      { Winner: 1 },
      1,
      ['ZeroLife', null],
      'You won',
      'Ana ran out of life.',
    ],
    ['the loser who conceded', { Winner: 1 }, 0, ['Conceded', null], 'You lost', 'Bo won. You conceded.'],
    [
      'the loser on the board',
      { Winner: 1 },
      0,
      ['ZeroLife', null],
      'You lost',
      'Bo won. You ran out of life.',
    ],
    [
      'the winner of three, two others lost',
      { Winner: 0 },
      0,
      [null, 'Conceded', 'ZeroLife'],
      'You won',
      'Bo conceded and Cy ran out of life.',
    ],
    [
      'a loser of three',
      { Winner: 2 },
      0,
      ['EmptyLibrary', 'Conceded', null],
      'You lost',
      'Cy won. You had to draw from an empty library and Bo conceded.',
    ],
    [
      'the last of four who all gave up',
      { Winner: 0 },
      3,
      [null, 'Conceded', 'Conceded', 'Conceded'],
      'You lost',
      'Ana won. You, Bo and Cy conceded.',
    ],
    [
      'two ways of losing',
      { Winner: 0 },
      2,
      [null, 'Conceded', 'ZeroLife', 'Conceded'],
      'You lost',
      'Ana won. You ran out of life and Bo and Di conceded.',
    ],
    [
      'losses that are each their own',
      { Winner: 0 },
      0,
      [null, 'LeaderFell', 'LeaderFell'],
      'You won',
      'Bo fell with their leader and Cy fell with their leader.',
    ],
    ['a seat still in when someone else won', { Winner: 1 }, 0, [null, null], 'Bo won', null],
    ['a draw with nobody to blame', 'Draw', 0, [null, null], 'The game is a draw', 'Nobody won.'],
    [
      'a draw both lost',
      'Draw',
      0,
      ['ZeroLife', 'ZeroLife'],
      'The game is a draw',
      'You and Bo ran out of life.',
    ],
    ['a game seen without a view', { Winner: 1 }, 0, [], 'Bo won', null],
    ['a game seen by nobody', { Winner: 1 }, null, [null, 'Conceded'], 'Bo won', 'Bo conceded.'],
    ['a draw without a view', 'Draw', 0, [], 'The game is a draw', 'Nobody won.'],
  ]
  it.each(cases)('%s', (_what, result, me, lost, headline, detail) => {
    expect(describeResult(result, me, name, players(...lost))).toEqual({ headline, detail })
  })

  it('names the loop of a draw by a loop that would never end', () => {
    expect(
      describeResult('Draw', 0, name, players(null, null), null, ['Polyraptor', 'Aether Flash']),
    ).toEqual({
      headline: 'The game is a draw',
      detail:
        'Polyraptor and Aether Flash would loop forever with no one able to stop it: the game is a draw.',
    })
  })
})

describe('describeResult for teams', () => {
  const cases: [string, Teams | null, number | null, (LossReason | null)[], string, string | null][] = [
    [
      'a winner of Two-Headed Giant',
      GIANT,
      1,
      [null, null, 'ZeroLife', 'ZeroLife'],
      'Your team won',
      'Team 1 wins — Ana & Bo. Team 2 (Cy & Di) ran out of life.',
    ],
    [
      'a loser of Teams',
      ALTERNATE,
      1,
      [null, 'Conceded', null, 'Conceded'],
      'You lost',
      'Team 1 wins — Ana & Cy. You and Di conceded.',
    ],
    [
      'a head whose team conceded',
      GIANT,
      3,
      [null, null, 'Conceded', 'Conceded'],
      'You lost',
      'Team 1 wins — Ana & Bo. Your team conceded.',
    ],
    [
      'the heads the other team conceded to',
      GIANT,
      0,
      [null, null, 'Conceded', 'Conceded'],
      'Your team won',
      'Team 1 wins — Ana & Bo. Team 2 (Cy & Di) conceded.',
    ],
    [
      'a head whose team ran out of its one life',
      GIANT,
      2,
      [null, null, 'ZeroLife', 'ZeroLife'],
      'You lost',
      'Team 1 wins — Ana & Bo. Your team ran out of life.',
    ],
    [
      'the heads who took the one life of the other team',
      GIANT,
      1,
      [null, null, 'ZeroLife', 'ZeroLife'],
      'Your team won',
      'Team 1 wins — Ana & Bo. Team 2 (Cy & Di) ran out of life.',
    ],
    ['a game seen by nobody', ALTERNATE, null, [], 'Team 1 wins — Ana & Cy', null],
    ['a table whose teams are not known', null, 0, [], 'Team 1 wins', null],
  ]
  it.each(cases)('%s', (_what, teams, me, lost, headline, detail) => {
    expect(describeResult({ Team: 0 }, me, name, players(...lost), teams)).toEqual({ headline, detail })
  })
})

it.each<[number, string]>([
  [2, "Your team fell to Ana's attack for 12."],
  [3, "Your team fell to Ana's attack for 12."],
  [0, 'Team 2 (Cy & Di) fell to your attack for 12.'],
])('names the fall of a team once, seen from seat %i', (me, how) => {
  const seats = players(null, null, 'ZeroLife', 'ZeroLife').map((player) =>
    player.seat === 3 ? { ...player, fall: { how: 'Attack', by: 0, amount: 12 } satisfies Fall } : player,
  )
  expect(describeResult({ Team: 0 }, me, name, seats, GIANT).detail).toBe(`Team 1 wins — Ana & Bo. ${how}`)
})

describe('endKind', () => {
  const cases: [string, GameResult, number | null, (LossReason | null)[], EndKind][] = [
    ['the viewer won on the board', { Winner: 0 }, 0, [null, 'ZeroLife'], 'won'],
    ['the viewer lost on the board', { Winner: 1 }, 0, ['EmptyLibrary', null], 'lost'],
    ['the viewer watches a game another seat won', { Winner: 1 }, 2, [null, null, 'ZeroLife'], 'lost'],
    ['a draw', 'Draw', 0, [null, null], 'drawn'],
    ['the other seat conceded', { Winner: 0 }, 0, [null, 'Conceded'], 'conceded'],
    ['the viewer conceded', { Winner: 1 }, 0, ['Conceded', null], 'conceded'],
    [
      'a seat left a game of three and the third ran out of life',
      { Winner: 0 },
      0,
      [null, 'Conceded', 'ZeroLife'],
      'conceded',
    ],
    ['three seats that all lost on the board', { Winner: 0 }, 0, [null, 'ZeroLife', 'EmptyLibrary'], 'won'],
    [
      'a concession while a seat is still in, which is no end by concession',
      { Winner: 0 },
      0,
      [null, 'Conceded', null],
      'won',
    ],
    ['the result is all that is known', { Winner: 1 }, 0, [], 'lost'],
    ['the result is all that is known and it is a win', { Winner: 0 }, 0, [], 'won'],
  ]

  it.each(cases)('%s is %s', (_what, result, me, lost, kind) => {
    expect(endKind(result, me, players(...lost))).toBe(kind)
  })

  it.each<[string, number, (LossReason | null)[], EndKind]>([
    ['a member of the winning team', 2, [null, 'ZeroLife', null, 'ZeroLife'], 'won'],
    ['a member of the losing team', 1, [null, 'ZeroLife', null, 'ZeroLife'], 'lost'],
    ['a team that conceded', 0, [null, 'Conceded', null, 'ZeroLife'], 'conceded'],
  ])('a team win for %s is %s', (_what, me, lost, kind) => {
    expect(endKind({ Team: 0 }, me, players(...lost), ALTERNATE)).toBe(kind)
  })
})

describe('seatOutcomes', () => {
  it('says who won, who lost and how, in seat order, and which seat is the viewer', () => {
    expect(seatOutcomes({ Winner: 0 }, 0, name, players(null, 'Conceded', 'ZeroLife'))).toEqual([
      { seat: 0, name: 'Ana', you: true, status: 'Winner', life: 20, team: null },
      { seat: 1, name: 'Bo', you: false, status: 'Conceded', life: 0, team: null },
      { seat: 2, name: 'Cy', you: false, status: 'Ran out of life', life: 0, team: null },
    ])
  })

  it('makes every member of the winning team a winner, also one who fell, and gives each seat its team', () => {
    const outcomes = seatOutcomes({ Team: 1 }, 0, name, players(null, 'ZeroLife', null, null), ALTERNATE)
    expect(outcomes.map((entry) => [entry.status, entry.team])).toEqual([
      ['Still in', 0],
      ['Winner', 1],
      ['Still in', 0],
      ['Winner', 1],
    ])
  })

  it('marks every seat that did not lose as Draw when the game is drawn', () => {
    expect(seatOutcomes('Draw', 1, name, players(null, null)).map((entry) => entry.status)).toEqual([
      'Draw',
      'Draw',
    ])
  })

  it('has nothing to list without a view', () => {
    expect(seatOutcomes({ Winner: 0 }, 0, name, [])).toEqual([])
  })
})

describe('lossNote', () => {
  it.each([
    'ZeroLife',
    'EmptyLibrary',
    'Poison',
    'Conceded',
    'CommanderDamage',
    'OpponentReachedLife',
    'LeaderFell',
  ] as const)('says %s in one line of a pod', (reason) => {
    expect(lossNote(reason).length).toBeGreaterThan(0)
    expect(lossNote(reason).length).toBeLessThanOrEqual(22)
  })
})
