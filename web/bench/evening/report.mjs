/** An evening in numbers: what a whole game costs the one who plays it. */
import { readFileSync } from 'node:fs'

const sum = (values) => values.reduce((total, one) => total + one, 0)
const seconds = (ms) => Math.round(ms / 1000)
const far = (from, to) => (from === null || to === null ? 0 : Math.hypot(from.x - to.x, from.y - to.y))
/** A jump of the eye, in px: more than a hand's width of the screen. */
const HOP_PX = 350
/** What a seat sends to be done with a question: an answer, or a yield ("End turn"), which passes at once. */
const SETTLES = /^(Answer|Yield)/
/** A thing that comes under the resting pointer this long after a press was not brought there by it. */
const RESTING_MS = 700

/** The numbers of one record. A turn's seconds are split into those in which the seat is asked and those in which it waits. */
export function summary(file, game) {
  const lines = readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))
  const out = lines.find((line) => line.what === 'screen' && line.key === 'over' && line.is !== '')
  const last = lines.at(-1)
  const first = lines.find((line) => line.what === 'asked')?.t ?? lines[0].t
  const end = out?.t ?? last.t
  const turns = new Map()
  const turnOf = (number, active) => {
    const key = `${number}`
    if (!turns.has(key)) turns.set(key, { number, active, asked: 0, waited: 0, questions: 0, single: 0 })
    return turns.get(key)
  }
  const kinds = {}
  let open = null
  let from = first
  let where = null
  let hops = 0
  let travel = 0
  let eye = null
  let longest = 0
  const spend = (t, turn, asking) => {
    const ms = Math.max(0, Math.min(t, end) - Math.min(from, end))
    if (turn !== null) turn[asking ? 'asked' : 'waited'] += ms
    if (!asking) longest = Math.max(longest, ms)
    from = t
  }
  for (const line of lines) {
    if (line.what === 'events') {
      // A turn that begins ends the seconds of the one before.
      if (where === null || where.number !== line.turn) {
        spend(line.t, where, open !== null)
        where = turnOf(line.turn, line.active)
      }
    } else if (line.what === 'asked' && line.t <= end) {
      where ??= turnOf(line.turn, line.active)
      if (open === null) spend(line.t, where, false)
      open = line
      where.questions += 1
      if (line.answers <= 1) where.single += 1
      const kind = (kinds[line.kind] ??= { questions: 0, single: 0, ms: 0 })
      kind.questions += 1
      if (line.answers <= 1) kind.single += 1
    } else if (line.what === 'sent' && SETTLES.test(line.type) && open !== null) {
      kinds[open.kind].ms += line.t - open.t
      spend(line.t, where, true)
      open = null
    } else if (line.what === 'answered') {
      const places = [line.before.question, ...line.presses].filter(Boolean)
      for (const place of places) {
        const step = far(eye, place)
        travel += step
        if (step > HOP_PX) hops += 1
        eye = place
      }
    }
  }
  const under = lines.filter(
    (line) =>
      line.what === 'screen' &&
      line.key === 'under' &&
      line.t <= end &&
      line.sincePress > RESTING_MS &&
      line.is?.startsWith('button') &&
      line.was !== undefined,
  )
  const all = [...turns.values()]
  return {
    id: game.id,
    size: game.size,
    over: last.ended === true,
    seconds: seconds(end - first),
    played: seconds(last.t - first),
    turns: all.length,
    asked: seconds(sum(all.map((one) => one.asked))),
    waited: seconds(sum(all.map((one) => one.waited))),
    longest: seconds(longest),
    questions: sum(all.map((one) => one.questions)),
    single: sum(all.map((one) => one.single)),
    presses: sum(lines.filter((line) => line.what === 'answered').map((line) => line.presses.length)),
    hops,
    travel: Math.round(travel),
    under: under.length,
    stuck: lines.filter((line) => line.what === 'answered' && /^(stuck|failed)/.test(line.said)).length,
    errors: lines.filter((line) => line.what === 'error').length,
    kinds,
    byTurn: all.map((one) => ({ ...one, asked: seconds(one.asked), waited: seconds(one.waited) })),
  }
}

const HEAD = [
  ['turns', 'Turns'],
  ['seconds', 'Seconds'],
  ['waited', 'waiting'],
  ['asked', 'asked'],
  ['questions', 'Questions'],
  ['single', 'one answer'],
  ['presses', 'Presses'],
  ['hops', 'Eye jumps'],
  ['under', 'New under the pointer'],
  ['stuck', 'Stuck'],
]
const hour = (games, key) => {
  const total = sum(games.map((game) => game.seconds))
  return total === 0 ? 0 : Math.round((3600 * sum(games.map((game) => game[key]))) / total)
}

const hundred = (games, key) => {
  const total = sum(games.map((game) => game.turns))
  return total === 0 ? 0 : Math.round((100 * sum(games.map((game) => game[key]))) / total)
}

/** One table for each version, and the same games in a hundred turns and in an hour of play side by side. */
export function write(versions) {
  const parts = ['# An evening at the table', '']
  for (const { label, games } of versions) {
    parts.push(`## ${label}`, '', `| Game | Size | ${HEAD.map(([, name]) => name).join(' | ')} |`)
    parts.push(`|${' --- |'.repeat(HEAD.length + 2)}`)
    for (const game of games)
      parts.push(`| ${game.id} | ${game.size} | ${HEAD.map(([key]) => game[key]).join(' | ')} |`)
    parts.push('')
  }
  // A quicker game holds more turns in an hour, so what a turn costs is told first.
  for (const [title, rate] of [
    ['In a hundred turns', hundred],
    ['In an hour of play', hour],
  ]) {
    parts.push(`| ${title} | ${versions.map((one) => one.label).join(' | ')} |`)
    parts.push(`|${' --- |'.repeat(versions.length + 1)}`)
    for (const [key, name] of HEAD)
      parts.push(`| ${name} | ${versions.map((one) => rate(one.games, key)).join(' | ')} |`)
    parts.push('')
  }
  return `${parts.join('\n')}\n`
}
