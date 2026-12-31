/**
 * How long an object stands on the stack in recorded evenings: docs/ui-measure.md, Interruptions.
 *
 *   node web/bench/evening/rounds.mjs <evening dir> [<evening dir> ...]
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { interval } from '../lib/stats.mjs'

/**
 * Every object that left the stack: the seconds since the stack last changed, and whether the player was asked at
 * priority meanwhile. `frames` are the messages of the server in order, each with its time `t` in ms.
 */
export function rounds(frames) {
  const found = []
  let height = 0
  let since = null
  let asked = false
  for (const { t, message } of frames) {
    if (message.type === 'Decision' && 'Priority' in message.decision.kind) asked = true
    const count = message.type === 'Events' ? message.table.stack.count : height
    if (count === height) continue
    if (count < height && since !== null) found.push({ seconds: (t - since) / 1000, asked })
    height = count
    since = t
    asked = false
  }
  return found
}

function framesOf(file) {
  return readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))
    .filter((frame) => frame.way === 'in')
    .map((frame) => ({ t: Number(frame.t), message: JSON.parse(frame.text) }))
}

/** The mean seconds over the games with its interval, each game weighed by its objects. */
function line(games) {
  const held = games.filter((game) => game.length > 0)
  if (held.length === 0) return '-'
  const means = held.map((game) => game.reduce((sum, one) => sum + one.seconds, 0) / game.length)
  const weights = held.map((game) => game.length)
  const { mean, low, high } = interval(means, weights)
  return `${mean.toFixed(2)} s (${low.toFixed(2)} to ${high.toFixed(2)}), ${weights.reduce((a, b) => a + b)} objects`
}

if (import.meta.main) {
  const games = process.argv.slice(2).flatMap((dir) =>
    readdirSync(dir)
      .map((id) => ({ kind: id.replace(/-\d+$/, ''), file: path.join(dir, id, 'frames.jsonl') }))
      .filter((game) => existsSync(game.file))
      .map((game) => ({ kind: game.kind, found: rounds(framesOf(game.file)) })),
  )
  for (const kind of new Set(games.map((game) => game.kind))) {
    const those = games.filter((game) => game.kind === kind).map((game) => game.found)
    console.log(`${kind}: ${line(those)}`)
    for (const asked of [false, true])
      console.log(
        `  ${asked ? 'you were asked' : 'you were not asked'}: ${line(those.map((game) => game.filter((one) => one.asked === asked)))}`,
      )
  }
}
