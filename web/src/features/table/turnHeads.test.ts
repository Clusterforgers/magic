// Goal: the head of each turn in the log says whose turn it was and its round in the words of the turn badge, for every table size, first player, seat that is out, extra turn and way teams take turns, counted back from the turn the view is in; a log cut short or gone back in names only what it can count.
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import { pub } from '@/test-utils/turnEvents'
import type { PlayerView, TeamMode } from '@/protocol/generated'
import { turnHeads } from './turnHeads'
import type { TurnsView } from './turnHeads'

const name = (seat: number): string => ['Ann', 'Bo', 'Cy', 'Di', 'Ed', 'Flo'][seat] ?? `Seat ${seat + 1}`

type Turn = number | { extra: number }

const seatOf = (turn: Turn): number => (typeof turn === 'number' ? turn : turn.extra)

/** The log of `turns`, the first numbered `from`; the place of a turn's line is its number. */
const logOf = (turns: readonly Turn[], from = 1): LogEntry[] =>
  turns.map((turn, at) => ({
    seq: from + at,
    event: pub({
      TurnBegan: {
        number: from + at,
        active: seatOf(turn),
        ...(typeof turn === 'number' ? {} : { extra: true }),
      },
    }),
  }))

const viewOf = (
  seats: number,
  first: number,
  number: number,
  round: number,
  mode?: TeamMode,
  teams: number[] = [],
): TurnsView => ({
  players: Array.from({ length: seats }, (_, seat) => ({ seat }) as PlayerView),
  first_player: first,
  teams: mode === undefined ? null : { mode, seats: teams },
  turn: { number, round },
})

const heads = (log: LogEntry[], view: TurnsView, viewer: number | null = null): string[] => [
  ...new Map([...turnHeads(log, view, viewer, name)].toSorted(([a], [b]) => a - b)).values(),
]

describe('the rounds of single turns', () => {
  it.each([
    { seats: 2, first: 0 },
    { seats: 2, first: 1 },
    { seats: 4, first: 2 },
    { seats: 6, first: 5 },
  ])('at $seats seats from seat $first', ({ seats, first }) => {
    const turns = Array.from({ length: seats * 3 }, (_, at) => (first + at) % seats)
    expect(heads(logOf(turns), viewOf(seats, first, turns.length, 3))).toEqual(
      turns.map((seat, at) => `${name(seat)}'s turn · Round ${Math.floor(at / seats) + 1}`),
    )
  })

  it('go on past a seat that is out and through an extra turn', () => {
    const turns: Turn[] = [0, 1, 2, 0, { extra: 0 }, 2, 0]
    expect(heads(logOf(turns), viewOf(3, 0, 7, 3))).toEqual([
      "Ann's turn · Round 1",
      "Bo's turn · Round 1",
      "Cy's turn · Round 1",
      "Ann's turn · Round 2",
      "Ann's extra turn · Round 2",
      "Cy's turn · Round 2",
      "Ann's turn · Round 3",
    ])
  })

  it("names the viewer's own turns as theirs", () => {
    expect(heads(logOf([0, 1]), viewOf(2, 0, 2, 1), 1)).toEqual([
      "Ann's turn · Round 1",
      'Your turn · Round 1',
    ])
  })
})

describe('the rounds of teams', () => {
  it('name both heads of a Two-Headed Giant team, which has one turn a round', () => {
    const view = viewOf(4, 2, 4, 2, 'two_headed_giant', [0, 0, 1, 1])
    expect(heads(logOf([2, 0, 2, 0]), view, 1)).toEqual([
      "Cy & Di's turn · Round 1",
      'Your turn · Round 1',
      "Cy & Di's turn · Round 2",
      'Your turn · Round 2',
    ])
  })

  it('name each player where teammates take turns of their own', () => {
    const view = viewOf(4, 0, 5, 2, 'teams', [0, 1, 0, 1])
    expect(heads(logOf([0, 1, 2, 3, 0]), view).at(-2)).toBe("Di's turn · Round 1")
    expect(heads(logOf([0, 1, 2, 3, 0]), view).at(-1)).toBe("Ann's turn · Round 2")
  })

  it('name the party of a shared turn', () => {
    const view = viewOf(3, 0, 3, 2, 'shared_turns', [0, 0, 1])
    expect(heads(logOf([0, 2, 0]), view, 0)).toEqual([
      "Your party's turn · Round 1",
      "Cy's turn · Round 1",
      "Your party's turn · Round 2",
    ])
  })
})

describe('a log that does not hold everything', () => {
  it('counts back from the turn it is in', () => {
    expect(heads(logOf([1, 0, 1], 8), viewOf(2, 0, 10, 5))).toEqual([
      "Bo's turn · Round 4",
      "Ann's turn · Round 5",
      "Bo's turn · Round 5",
    ])
  })

  it('stops where a turn is missing', () => {
    const log = [...logOf([0], 1), ...logOf([0, 1], 5)]
    expect(heads(log, viewOf(2, 0, 6, 3))).toEqual(["Ann's turn · Round 3", "Bo's turn · Round 3"])
  })

  it('names nothing for a turn the view is not in', () => {
    expect(heads(logOf([0, 1]), viewOf(2, 0, 9, 5))).toEqual([])
  })
})
