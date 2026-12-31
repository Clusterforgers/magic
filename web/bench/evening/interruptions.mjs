/**
 * What holds a player up in recorded evenings, by kind: docs/ui-measure.md, Interruptions.
 *
 *   node web/bench/evening/interruptions.mjs <evening dir> [<evening dir of the other version>]
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { interval } from '../lib/stats.mjs'

/** A change this long after a press was not made by it. */
const BY_ITSELF_MS = 700
/** A wait after a press shorter than this is not felt. */
const FELT_MS = 400
/** The game going on with the others for less than this is no wait. */
const OTHERS_MS = 1000
/**
 * What covers a question without being in its way: the band that names a new turn stays in the page unseen between two
 * turns, the other two are the question itself.
 */
const PART_OF_IT = new Set(['turn-banner', 'decision-window', 'choice-overlay'])
/** The parts that move and scroll beside the table by design: the log follows its newest line. */
const BESIDE = new Set(['', 'tabs-content', 'tabs-trigger'])
const SETTLES = /^(Answer|Yield)/
const COMBAT = new Set(['DeclareAttackers', 'DeclareBlockers'])

/** The kind of a stop at priority, from whose turn and step it is and what is on the stack. */
export function stopOf({ step, stack, top }, own) {
  if (stack > 0) return top?.seat === 0 ? 'stop: your own on the stack' : "stop: another's on the stack"
  if (own && /^Main/.test(step)) return `stop: your ${step === 'Main1' ? 'first' : 'second'} main phase`
  if (COMBAT.has(step)) return own ? 'stop: your combat' : "stop: another's combat"
  return own ? 'stop: another step of yours' : "stop: another step of another's turn"
}

/**
 * Every interruption of one record: `kind`, the seconds it took, its presses and the turn. `own` says whether a turn of
 * that seat is the player's own.
 */
export function interruptions(lines, own = (active) => active === 0) {
  const found = []
  const end =
    lines.find((line) => line.what === 'screen' && line.key === 'over' && line.is !== '')?.t ?? Infinity
  let open = null
  let turn = 0
  let sent = null
  let passed = null
  /** The notices that cover buttons, and since when they do so with a question open. */
  const notices = new Map()
  const uncover = (slot, at) => {
    const since = notices.get(slot)
    if (since === null || since === undefined) return
    found.push({ kind: `covers a question: ${slot}`, turn, ms: at - since, presses: 0 })
    notices.set(slot, null)
  }
  for (const line of lines) {
    if (line.t > end) break
    if (line.what === 'events') {
      turn = line.turn
      if (sent !== null && line.t - sent > FELT_MS)
        found.push({ kind: 'wait: the table answers a press', turn, ms: line.t - sent, presses: 0 })
      sent = null
    } else if (line.what === 'asked') {
      const kind = line.kind === 'Priority' ? stopOf(line, own(line.active)) : `question: ${line.kind}`
      open = { kind, id: line.id, turn: line.turn, ms: 0, presses: 0, from: line.t, asked: line }
      found.push(open)
      if (passed !== null && line.t - passed > OTHERS_MS)
        found.push({ kind: 'wait: the others play', turn: line.turn, ms: line.t - passed, presses: 0 })
      sent = null
      passed = null
      for (const [slot, since] of notices) if (since === null) notices.set(slot, line.t)
    } else if (line.what === 'sent' && SETTLES.test(line.type)) {
      if (open !== null) open.ms = line.t - open.from
      open = null
      sent = line.t
      passed = line.t
      for (const slot of notices.keys()) uncover(slot, line.t)
    } else if (line.what === 'answered') {
      const asked = found.findLast((one) => one.id === line.id)
      if (asked !== undefined) {
        asked.presses += line.presses.length
        asked.said = line.said
      }
    } else if (line.what === 'screen' && line.key === 'notices') {
      const slots = new Set(
        (line.is ?? '')
          .split(' | ')
          .filter((one) => one !== '' && !one.endsWith(' over 0'))
          .map((one) => one.split(' over ')[0])
          .filter((slot) => !PART_OF_IT.has(slot)),
      )
      for (const slot of slots) if (!notices.has(slot)) notices.set(slot, open === null ? null : line.t)
      for (const slot of [...notices.keys()])
        if (!slots.has(slot)) {
          uncover(slot, line.t)
          notices.delete(slot)
        }
    } else if (line.what === 'screen' && line.sincePress > BY_ITSELF_MS) {
      const parts = `${line.is ?? ''}`.split(' | ').filter((one) => !BESIDE.has(one))
      if (line.key === 'moved' && parts.length > 0)
        found.push({ kind: 'the page moves by itself', turn, ms: 0, presses: 0, parts })
      else if (line.key === 'scrolled' && parts.length > 0)
        found.push({ kind: 'a list scrolls by itself', turn, ms: 0, presses: 0, parts })
      else if (line.key === 'focus' && line.was !== undefined && line.was !== '' && line.is !== '')
        found.push({ kind: 'focus moves by itself', turn, ms: 0, presses: 0 })
    }
  }
  return found
}

const read = (file) =>
  readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))

/** The games of an evening: their interruptions and how many turns each had. */
export function gamesOf(dir) {
  return readdirSync(dir)
    .filter((id) => existsSync(path.join(dir, id, 'record.jsonl')))
    .map((id) => {
      const lines = read(path.join(dir, id, 'record.jsonl'))
      const mates = id.startsWith('giant') ? [0, 2] : id.startsWith('boss') ? [0, 1] : [0]
      const turns = new Set(lines.filter((line) => line.what === 'events').map((line) => line.turn)).size
      return { id, turns, found: interruptions(lines, (active) => mates.includes(active)) }
    })
}

const HEAD = ['Kind', 'In 100 turns', 'Presses', 'Seconds', 'Longest, s']

/** One table: each kind with what a hundred turns hold of it, with the interval over the games. */
export function table(games) {
  const kinds = [...new Set(games.flatMap(({ found }) => found.map((one) => one.kind)))]
  const rate = (pick, kind) => {
    const each = games.map(({ found, turns }) => {
      const of = found.filter((one) => kind === null || one.kind === kind)
      return (100 * of.reduce((sum, one) => sum + pick(one), 0)) / turns
    })
    return interval(
      each,
      games.map(({ turns }) => turns),
    )
  }
  const told = ({ mean, low, high }) => `${mean.toFixed(1)} (${low.toFixed(1)}..${high.toFixed(1)})`
  const rows = kinds
    .map((kind) => {
      const longest = Math.max(
        ...games.flatMap(({ found }) => found.filter((one) => one.kind === kind).map((one) => one.ms)),
      )
      return {
        kind,
        count: rate(() => 1, kind),
        presses: rate((one) => one.presses, kind),
        seconds: rate((one) => one.ms / 1000, kind),
        longest,
      }
    })
    .toSorted((a, b) => b.seconds.mean - a.seconds.mean || b.count.mean - a.count.mean)
  return [
    `| ${HEAD.join(' | ')} |`,
    `|${' --- |'.repeat(HEAD.length)}`,
    ...rows.map(
      ({ kind, count, presses, seconds, longest }) =>
        `| ${kind} | ${told(count)} | ${told(presses)} | ${told(seconds)} | ${(longest / 1000).toFixed(1)} |`,
    ),
  ].join('\n')
}

if (process.argv[1] === import.meta.filename)
  for (const dir of process.argv.slice(2)) {
    const games = gamesOf(path.resolve(dir))
    const turns = games.reduce((sum, one) => sum + one.turns, 0)
    console.log(`## ${dir}\n\n${games.length} games, ${turns} turns\n\n${table(games)}\n`)
  }
