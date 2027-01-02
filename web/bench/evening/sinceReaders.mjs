/**
 * Fresh readers of the rounds `since.mjs` pictured: docs/ui-measure.md, Since your last turn.
 *
 *   node web/bench/evening/sinceReaders.mjs prepare --pictures <dir> --out <dir> [--readers 2] [--per 4] [--seed 1] [--away]
 *   node web/bench/evening/sinceReaders.mjs judge --read <dir> --rounds <rounds.json> --facts <facts.json>
 *   node web/bench/evening/sinceReaders.mjs score --facts <facts.json> <dir> [<dir of the other version>]
 *
 * With `--away` a reader gets the pictures of their own turn alone, as somebody who looked away while the others played.
 * `prepare` deals every round at every size to `--readers` readers; none sees a round twice. Each packet's text goes to
 * one reader, who writes `answers/<packet>.json`. `facts.json` holds what there was to know at each round, a list of short
 * sentences for each question. `judge` writes the facts beside the answers for a judge, who notes in `marks/<packet>.json`
 * how many of them each answer holds; `score` adds the marks up.
 */
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'

/** What a reader is asked as their turn begins. */
export const QUESTIONS = ['left', 'came', 'attacks', 'own', 'threat']

const { positionals, values: options } = parseArgs({
  allowPositionals: true,
  options: {
    pictures: { type: 'string' },
    out: { type: 'string' },
    read: { type: 'string' },
    rounds: { type: 'string' },
    facts: { type: 'string' },
    readers: { type: 'string', default: '2' },
    per: { type: 'string', default: '4' },
    seed: { type: 'string', default: '1' },
    away: { type: 'boolean', default: false },
  },
})
const [deed, ...dirs] = positionals
const json = (file) => JSON.parse(readFileSync(file, 'utf8'))

const TABLES = {
  giant: 'This is Two-Headed Giant: Ana and Cy are a team against Bo and Di.',
  boss: 'This is a fight against a boss: Ana and Bo play together against Vex.',
}

/** The pictures of a round that show the others' turns (`GLANCES` of `since.mjs`). */
const OTHERS = 6

const SHOWN = options.away
  ? 'You looked away while the others took their turns. Of each round you get three pictures, as your own turn has just begun and some seconds apart.'
  : 'Of each round you get nine pictures in the order they were on your screen: the first six while the others took their turns, some seconds apart, as a player glances at the screen; the last three in your own turn, which has just begun, some seconds apart.'

const BRIEF = `You are playing Magic: The Gathering on a website with friends. You know the card game well. You are Ana: her cards are at the bottom. Three others play too, unless it is said otherwise, each against all.
You see several rounds, each of another game or another time. A round is what happened after your last turn until now, when your next turn has just begun. ${SHOWN} The art of the cards is missing on purpose: do not mention it.

For each round look at its pictures in order with the Read tool, every picture once, and then answer from them alone, as you would tell a friend who sits beside you and asks. Name cards and players. Be short: a player would take ten seconds to say it. Say "cannot tell" where you cannot; do not guess kindly.
1. "left": which permanents (no lands) left the table during the others' turns, anybody's, and why?
2. "came": which new things on the other players' side matter most to you now?
3. "attacks": who attacked whom during the others' turns?
4. "own": what changed on your own side: your life, your permanents, your cards?
5. "threat": what on the table could kill you before your next turn, and how close is it? Name the player and the numbers.
6. "where": for each of the five, in a few words, where on the screen you found it (or that you looked and did not find it).
7. "sure": for each of the five a number from 1 (guessing) to 5 (certain), as a list of five.
Do not look at any other file than the pictures named here.
`

function dice(seed) {
  let state = seed >>> 0
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    return state / 2 ** 32
  }
}

function prepare() {
  const shown = new Map()
  for (const file of readdirSync(options.pictures).filter((name) => name.endsWith('.jpg'))) {
    const [, id, size, at] = /^(.*)-(\d+)-(\d+)\.jpg$/.exec(file)
    if (options.away && Number(at) <= OTHERS) continue
    const key = `${id}@${size}`
    shown.set(key, [
      ...(shown.get(key) ?? []),
      { at: Number(at), file: path.resolve(options.pictures, file) },
    ])
  }
  const roll = dice(Number(options.seed))
  const order = [...shown.keys()]
    .flatMap((key) => Array.from({ length: Number(options.readers) }, () => ({ key, roll: roll() })))
    .toSorted((a, b) => a.roll - b.roll)
    .map(({ key }) => key)
  const per = Number(options.per)
  const packets = Array.from({ length: Math.ceil(order.length / per) }, () => [])
  const roundOf = (key) => key.split('@')[0]
  for (const key of order) {
    const free = packets.filter(
      (packet) => packet.length < per && !packet.some((one) => roundOf(one) === roundOf(key)),
    )
    const least = free.toSorted((a, b) => a.length - b.length)[0]
    if (least === undefined) packets.push([key])
    else least.push(key)
  }
  for (const place of ['answers', 'marks']) mkdirSync(path.join(options.out, place), { recursive: true })
  packets.forEach((packet, index) => {
    const name = `packet-${index + 1}`
    const list = packet.map((key, at) => {
      const files = shown
        .get(key)
        .toSorted((a, b) => a.at - b.at)
        .map(({ file }) => `  ${file}`)
      const kind = Object.keys(TABLES).find((one) => key.startsWith(one))
      return `Round ${at + 1}.${kind === undefined ? '' : ` ${TABLES[kind]}`}\n${files.join('\n')}`
    })
    const answers = path.resolve(options.out, 'answers', `${name}.json`)
    const shape = `[{"round": 1, ${QUESTIONS.map((one) => `"${one}": "..."`).join(', ')}, "where": "...", "sure": [1, 2, 3, 4, 5]}, ...]`
    const text = `${BRIEF}\n${list.join('\n\n')}\n\nWrite your answers as JSON into ${answers}:\n${shape}\n`
    writeFileSync(path.join(options.out, `${name}.txt`), text)
  })
  writeFileSync(path.join(options.out, 'key.json'), JSON.stringify(packets, null, 1))
  console.log(`${packets.length} packets`)
}

/** Each answered packet with what there was to know of its rounds. */
function judge() {
  const truths = new Map(json(options.rounds).map((round) => [round.id, round.truth]))
  const facts = json(options.facts)
  for (const [index, packet] of json(path.join(options.read, 'key.json')).entries()) {
    const name = `packet-${index + 1}`
    const answers = json(path.join(options.read, 'answers', `${name}.json`))
    const sheet = packet.map((key, at) => {
      const id = key.split('@')[0]
      const answer = answers.find((one) => one.round === at + 1)
      return { round: at + 1, facts: facts[id], truth: truths.get(id), answer }
    })
    writeFileSync(path.join(options.read, `judge-${name}.json`), JSON.stringify(sheet, null, 1))
  }
}

/** The share of facts known over the rounds, each round and size one unit, with its 95 % interval. */
function interval(units) {
  const roll = dice(7)
  const share = (some) =>
    some.reduce((sum, one) => sum + one.known, 0) / some.reduce((sum, one) => sum + one.of, 0)
  const draws = Array.from({ length: 2000 }, () =>
    share(units.map(() => units[Math.floor(roll() * units.length)])),
  ).toSorted((a, b) => a - b)
  const percent = (one) => Math.round(100 * one)
  return `${percent(share(units))} % (${percent(draws[50])} to ${percent(draws[1949])})`
}

function score() {
  const facts = json(options.facts)
  const rows = []
  for (const dir of dirs)
    for (const [index, packet] of json(path.join(dir, 'key.json')).entries()) {
      const marks = json(path.join(dir, 'marks', `packet-${index + 1}.json`))
      packet.forEach((key, at) => {
        const [id, size] = key.split('@')
        const mark = marks.find((one) => one.round === at + 1)
        for (const question of QUESTIONS)
          rows.push({
            dir,
            id,
            size,
            question,
            known: mark[question].known,
            wrong: mark[question].wrong,
            of: facts[id][question].length,
          })
      })
    }
  for (const size of ['all', ...new Set(rows.map((row) => row.size))])
    for (const question of [...QUESTIONS, 'all']) {
      const cells = dirs.map((dir) => {
        const own = rows.filter(
          (row) =>
            row.dir === dir &&
            (size === 'all' || row.size === size) &&
            (question === 'all' || row.question === question) &&
            row.of > 0,
        )
        const units = [...new Set(own.map((row) => row.id))].map((id) => {
          const round = own.filter((row) => row.id === id)
          const sum = (key) => round.reduce((total, row) => total + row[key], 0)
          return { known: sum('known'), of: sum('of'), wrong: sum('wrong') }
        })
        const sum = (key) => units.reduce((total, row) => total + row[key], 0)
        return `${sum('known')} of ${sum('of')} = ${interval(units)}, ${sum('wrong')} wrong`
      })
      console.log(`| ${size} | ${question} | ${cells.join(' | ')} |`)
    }
}

if (deed === 'prepare') prepare()
else if (deed === 'judge') judge()
else if (deed === 'score') score()
else throw new Error('usage: sinceReaders.mjs prepare|judge|score')
