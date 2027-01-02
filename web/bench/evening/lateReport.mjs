/** The counts of a long game and their table: what `late.mjs` writes. */
import { readFileSync } from 'node:fs'
import { readFrame } from '../lib/frame.mjs'
import { waits } from './waits.mjs'

/** A frame longer than this is seen as a stop. */
const SLOW_MS = 50

const sum = (values) => values.reduce((all, one) => all + one, 0)
const share = (values, at) => {
  const sorted = values.toSorted((a, b) => a - b)
  return sorted.length === 0 ? 0 : sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * at))]
}
const tally = (names) => {
  const found = {}
  for (const name of names) found[name] = (found[name] ?? 0) + 1
  return Object.fromEntries(Object.entries(found).toSorted((a, b) => b[1] - a[1]))
}

/** The counts of one game: `saw` is what `lateWatch` held, `from` the page time and `since` the clock the count began at. */
export function counted({ id, size, turns, permanents, from, since, saw, frames }) {
  const within = (list) => list.filter((one) => one.at >= from)
  const slow = within(saw.frames).filter((one) => one.ms > SLOW_MS)
  const messages = readFileSync(frames, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))
    .map(({ t, way, text }) => ({ t, way, message: way === 'in' ? readFrame(text) : JSON.parse(text) }))
  const waited = waits(messages.filter(({ t, message }) => t >= since || message.type === 'Snapshot'))
  const passes = waited.filter(({ cause }) => cause.startsWith('passes'))
  return {
    id,
    size,
    turns,
    permanents,
    seconds: (saw.ended - from) / 1000,
    slow: slow.map(({ ms, layout, forced, scripts }) => ({ ms, layout, forced, scripts })),
    presses: within(saw.presses).filter(({ drawn }) => drawn !== null),
    moves: tally(within(saw.moves).flatMap(({ what }) => what[0] ?? '')),
    shift: sum(within(saw.moves).map(({ value }) => value)),
    scrolls: tally(within(saw.scrolls).map(({ what }) => what)),
    asked: within(saw.asked).flatMap(({ shown }) => (shown === null ? [] : [shown])),
    waited: sum(waited.map(({ seconds }) => seconds)),
    empty: sum(passes.map(({ seconds }) => seconds)),
  }
}

/** What is counted in a minute of play: a late turn takes minutes, and its length is the person's own. */
const MINUTE = [
  ['Frames over 50 ms', ({ slow }) => slow.length, 0, ''],
  ['Time in them', ({ slow }) => sum(slow.map(({ ms }) => ms)) / 1000, 1, ' s'],
  [
    'Of it style and layout',
    ({ slow }) => sum(slow.map(({ layout, forced }) => layout + forced)) / 1000,
    1,
    ' s',
  ],
  ['Moves nobody asked for', ({ moves }) => sum(Object.values(moves)), 1, ''],
  // The log follows the game: its own list scrolls with every line.
  [
    'Lists that scroll by themselves',
    ({ scrolls }) =>
      sum(Object.entries(scrolls).flatMap(([name, n]) => (name === 'tabs-content' ? [] : [n]))),
    1,
    '',
  ],
  ['Waiting for the others', ({ waited }) => waited, 1, ' s'],
  ['Of it with nothing new to see', ({ empty }) => empty, 1, ' s'],
]

/** What is read off all the values of a game: the middle one, the 95th of a hundred, and the largest where it matters. */
const SPREAD = [
  ['A slow frame', ({ slow }) => slow.map(({ ms }) => ms), true],
  ['Press to the first change', ({ presses }) => presses.map(({ changed }) => changed), false],
  ['Press to the frame that shows it', ({ presses }) => presses.map(({ drawn }) => drawn), false],
  ['Question heard to question shown', ({ asked }) => asked, false],
]

const minutes = (games) => Math.max(sum(games.map(({ seconds }) => seconds)) / 60, 1 / 60)
const ROWS = [
  ['Minutes of play', (games) => minutes(games).toFixed(1)],
  ['Presses', (games) => String(sum(games.map(({ presses }) => presses.length)))],
  ...MINUTE.map(([name, value, digits, unit]) => [
    `${name}, a minute`,
    (games) => `${(sum(games.map(value)) / minutes(games)).toFixed(digits)}${unit}`,
  ]),
  ...SPREAD.map(([name, values, most]) => [
    `${name}: middle, 95 %${most ? ', slowest' : ''}`,
    (games) => {
      const all = games.flatMap(values)
      return `${[0.5, 0.95, ...(most ? [1] : [])].map((at) => Math.round(share(all, at))).join(', ')} ms`
    },
  ]),
]

/** The table of `runs`, one column for each size of each run. */
export function lateTableOf(runs) {
  const columns = runs.flatMap(({ dir, games }) =>
    [...new Set(games.map(({ size }) => size))]
      .toSorted()
      .toReversed()
      .map((size) => ({
        name: `${dir.split('/').at(-1)} ${size}`,
        games: games.filter((game) => game.size === size),
      })),
  )
  const line = (cells) => `| ${cells.join(' | ')} |`
  return [
    line(['', ...columns.map(({ name }) => name)]),
    line(['---', ...columns.map(() => '---')]),
    ...ROWS.map(([name, value]) => line([name, ...columns.map(({ games }) => value(games))])),
  ].join('\n')
}
