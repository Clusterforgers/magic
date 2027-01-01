/**
 * Where the table itself makes a player wait in recorded evenings: docs/ui-measure.md, Waits.
 *
 *   node web/bench/evening/waits.mjs <dir> [<dir of the other version>]
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { readFrame } from '../lib/frame.mjs'
import { interval } from '../lib/stats.mjs'

/** The name of an event, public or hidden. */
function nameOf(event) {
  const [inside] = Object.values(event)
  return typeof inside === 'string' ? inside : Object.keys(inside)[0]
}

/** The object on top of the stack: the one that came last. */
function onTop(objects) {
  return [...objects.values()].filter((one) => one.zone === 'Stack').toSorted((a, b) => b.id - a.id)[0]
}

/** What the table waited for before a batch: `kind` is the decision the others faced, `top` the top of the stack. */
function causeOf({ kind, first, top, like, step }) {
  if (kind !== 'Priority') return `others: ${kind ?? 'nobody'}`
  if (first !== 'PriorityPassed') return 'others: a play'
  if (top === undefined) return `passes: ${step}`
  return like ? 'passes: over one more of the same' : 'passes: over the stack'
}

/**
 * Every wait of the player at seat `me`: the seconds between two batches, or between the player's answer and the batch
 * after it, while no question of theirs stood, and its cause. `frames` are the messages in order, each with its time `t`
 * in ms and its `way` (`in` from the server, `out` from the page).
 */
export function waits(frames, me = 0) {
  const found = []
  const objects = new Map()
  let [since, asked, deciding, resolved] = [null, false, [], null]
  let step = ''
  for (const { t, way, message } of frames) {
    if (way === 'out') {
      if (!/^(Answer|Yield|PassAhead)/u.test(message.type)) continue
      if (asked) since = t
      asked = false
      continue
    }
    if (message.type === 'Decision') asked = true
    if (message.type === 'Withdrawn') asked = false
    if (message.type === 'Deciding') deciding = message.seats
    if (message.type === 'Snapshot') for (const one of message.state.objects) objects.set(one.id, one)
    if (message.type !== 'Events') continue
    const names = message.events.map(nameOf)
    const top = onTop(objects)
    if (since !== null && !asked && names.length > 0) {
      const kind = deciding.find(({ seat }) => seat !== me)?.kind
      const like = top !== undefined && top.name === resolved
      found.push({ seconds: (t - since) / 1000, cause: causeOf({ kind, first: names[0], top, like, step }) })
    }
    if (top !== undefined && message.gone.includes(top.id)) resolved = top.name
    for (const id of message.gone) objects.delete(id)
    for (const one of message.objects) objects.set(one.id, one)
    if (top === undefined && onTop(objects) !== undefined) resolved = null
    step = message.table.turn.step
    since = t
  }
  return found
}

/** The waits of one recorded game and how many turns it had. */
function read(file) {
  const frames = readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))
    .map(({ t, way, text }) => ({ t, way, message: way === 'in' ? readFrame(text) : JSON.parse(text) }))
  const turns = frames.reduce((most, { message }) => Math.max(most, message.table?.turn.number ?? 0), 1)
  return { turns, found: waits(frames) }
}

/** Seconds and counts of each cause in a hundred turns, with the interval over the games. */
export function byCause(games) {
  const causes = new Set(games.flatMap(({ found }) => found.map((one) => one.cause)))
  const weights = games.map(({ turns }) => turns)
  const rate = (value) =>
    interval(
      games.map((game) => (value(game.found) / game.turns) * 100),
      weights,
    )
  const row = (cause, held) => ({
    cause,
    count: rate((found) => held(found).length),
    seconds: rate((found) => held(found).reduce((sum, one) => sum + one.seconds, 0)),
  })
  return [
    row('all', (found) => found),
    ...[...causes]
      .map((cause) => row(cause, (found) => found.filter((one) => one.cause === cause)))
      .toSorted((a, b) => b.seconds.mean - a.seconds.mean),
  ]
}

if (import.meta.main) {
  const told = process.argv.slice(2).map((dir) => {
    const games = readdirSync(dir)
      .map((id) => path.join(dir, id, 'frames.jsonl'))
      .filter((file) => existsSync(file))
      .map(read)
    const turns = games.reduce((sum, game) => sum + game.turns, 0)
    console.log(`${dir}: ${games.length} games, ${turns} turns`)
    return byCause(games)
  })
  const span = ({ mean, low, high }) => `${mean.toFixed(1)} (${low.toFixed(1)} to ${high.toFixed(1)})`
  console.log('| In 100 turns | ' + told.map(() => 'Times | Seconds').join(' | ') + ' |')
  console.log('| --- | ' + told.map(() => '--- | ---').join(' | ') + ' |')
  for (const cause of new Set(told.flatMap((rows) => rows.map((row) => row.cause)))) {
    const cells = told.map((rows) => {
      const row = rows.find((one) => one.cause === cause)
      return row === undefined ? '- | -' : `${span(row.count)} | ${span(row.seconds)}`
    })
    console.log(`| ${cause} | ${cells.join(' | ')} |`)
  }
}
