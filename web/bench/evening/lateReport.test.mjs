// Goal: the table of a long game counts a minute of play over every game of a size, whatever its length, leaves the log's own scrolling out, and reads spreads off all the values.
import { describe, expect, it } from 'vitest'
import { lateTableOf } from './lateReport.mjs'

const game = (size, seconds, slow, more = {}) => ({
  size,
  seconds,
  slow: slow.map((ms) => ({ ms, layout: ms / 4, forced: ms / 4 })),
  presses: [],
  moves: {},
  scrolls: {},
  asked: [],
  waited: 0,
  empty: 0,
  ...more,
})
/** The cells of the row called `name`. */
const row = (games, name) =>
  lateTableOf([{ dir: 'x/run', games }])
    .split('\n')
    .map((line) => line.split(' | ').map((cell) => cell.replaceAll('|', '').trim()))
    .find(([first]) => first === name)
    ?.slice(1)

describe('the table of a long game', () => {
  it.each([
    ['one game', [game('a', 60, [100, 200])], 'Frames over 50 ms, a minute', ['2']],
    ['a longer one', [game('a', 120, [100, 200])], 'Frames over 50 ms, a minute', ['1']],
    ['two games', [game('a', 30, [100]), game('a', 90, [300])], 'Time in them, a minute', ['0.2 s']],
    ['layout', [game('a', 60, [1000, 3000])], 'Of it style and layout, a minute', ['2.0 s']],
    [
      'two sizes',
      [game('1400x900', 60, [60]), game('390x844', 60, [])],
      'Frames over 50 ms, a minute',
      ['0', '1'],
    ],
    [
      'the log',
      [game('a', 60, [], { scrolls: { 'tabs-content': 9, 'tile-strip': 2 } })],
      'Lists that scroll by themselves, a minute',
      ['2.0'],
    ],
    [
      'moves',
      [game('a', 120, [], { moves: { one: 3, two: 1 } })],
      'Moves nobody asked for, a minute',
      ['2.0'],
    ],
    ['a spread', [game('a', 60, [60, 80, 400])], 'A slow frame: middle, 95 %, slowest', ['80, 400, 400 ms']],
    ['no value', [game('a', 60, [])], 'Press to the first change: middle, 95 %', ['0, 0 ms']],
  ])('counts %s', (_what, games, name, cells) => {
    expect(row(games, name)).toEqual(cells)
  })
})
