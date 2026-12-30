/**
 * Fresh readers of what the questions of real cards say (docs/ui-measure.md, What a question says): the same moments of
 * the same games as two versions of the page draw them.
 *
 *   node web/bench/asks-readers.mjs prepare --out <dir> --before a.jsonl --after b.jsonl --before-words a.words.jsonl
 *     --after-words b.words.jsonl --a <url of the old page> --b <url of the new one> [--count 40] [--readers 5] [--seed 1]
 *   node web/bench/asks-readers.mjs judge --out <dir>    the answers, without which version they are of, for a judge
 *   node web/bench/asks-readers.mjs score --out <dir>    what the judge found, version by version
 */
import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { packets } from './lib/readers.mjs'
import { interval, random } from './lib/stats.mjs'

const { positionals, values: options } = parseArgs({
  allowPositionals: true,
  options: {
    out: { type: 'string' },
    before: { type: 'string' },
    after: { type: 'string' },
    'before-words': { type: 'string' },
    'after-words': { type: 'string' },
    a: { type: 'string' },
    b: { type: 'string' },
    count: { type: 'string', default: '40' },
    readers: { type: 'string', default: '5' },
    packet: { type: 'string', default: '40' },
    seed: { type: 'string', default: '1' },
    phones: { type: 'string', default: '0.3' },
  },
})
if (options.out === undefined)
  throw new Error('usage: node web/bench/asks-readers.mjs prepare|judge|score --out <dir>')
const dir = path.resolve(options.out)
const FIELDS = ['asked', 'card', 'first', 'nothing']
const DESK = '1400x900'
const PHONE = '390x844'

const lines = (file) =>
  readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))

/** The decision without its words: what tells the same moment in two runs. */
function moment({ card, kind, decision, state }) {
  const bare = structuredClone(decision)
  for (const kept of Object.values(bare.kind)) {
    if (typeof kept !== 'object' || kept === null) continue
    delete kept.text
    delete kept.wording
  }
  return JSON.stringify([card, kind, bare, state])
}

/** What a reader has to go by at one size: the words, the quote and the buttons. */
const seen = (row) => JSON.stringify([row?.question, row?.quote, row?.quoteCut, row?.buttons])

function prepare() {
  const [before, after] = [lines(options.before), lines(options.after)]
  const places = new Map(before.map((record, index) => [moment(record), index + 1]))
  const said = (file) => new Map(lines(file).map((row) => [`${row.at} ${row.size}`, row]))
  const [old, now] = [said(options['before-words']), said(options['after-words'])]
  const pairs = after.flatMap((record, index) => {
    const a = places.get(moment(record))
    if (a === undefined) return []
    return [DESK, PHONE].flatMap((size) => {
      const [was, is] = [old.get(`${a} ${size}`), now.get(`${index + 1} ${size}`)]
      if (was?.question === undefined || is?.question === undefined || seen(was) === seen(is)) return []
      return [{ a, b: index + 1, size, card: record.card, kind: record.kind, was, is }]
    })
  })
  // One question of a card, and no more than two of one form: "Choose how to cast it." is asked by 47 cards.
  const next = random(Number(options.seed))
  const mixed = pairs.map((pair) => [next(), pair]).sort((a, b) => a[0] - b[0])
  const phones = Math.round(Number(options.count) * Number(options.phones))
  const cards = new Set()
  const forms = new Map()
  const chosen = []
  for (const [, pair] of mixed) {
    const form = pair.was.question.replaceAll(pair.card.split(' // ')[0], '~')
    const wanted = pair.size === PHONE ? phones : Number(options.count) - phones
    if (chosen.filter((one) => one.size === pair.size).length >= wanted) continue
    if (cards.has(pair.card) || (forms.get(form) ?? 0) >= 2) continue
    cards.add(pair.card)
    forms.set(form, (forms.get(form) ?? 0) + 1)
    chosen.push({ ...pair, record: after[pair.b - 1] })
  }
  mkdirSync(path.join(dir, 'answers'), { recursive: true })
  mkdirSync(path.join(dir, 'judged'), { recursive: true })
  const questions = chosen.map(({ record, ...pair }, index) => ({
    id: `q${String(index + 1).padStart(2, '0')}`,
    ...pair,
    text: record.asking?.text ?? '',
    options: Object.values(record.decision.kind)[0],
  }))
  for (const [side, asks, url] of [
    ['a', options.before, options.a],
    ['b', options.after, options.b],
  ])
    for (const size of [DESK, PHONE]) {
      const picked = questions.filter((one) => one.size === size).map((one) => one[side])
      if (picked.length === 0) continue
      execFileSync(
        process.execPath,
        [
          path.join(import.meta.dirname, 'asks.mjs'),
          ...['--asks', asks, '--url', url, '--sizes', size],
          ...['--pick', picked.join(','), '--shots', path.join(dir, 'pictures', side)],
        ],
        { stdio: 'inherit' },
      )
    }
  const made = packets(
    questions.map((one) => one.id),
    ['a', 'b'],
    { readers: Number(options.readers), packet: Number(options.packet), seed: Number(options.seed) },
  )
  for (const packet of made) {
    const place = path.join(dir, packet.name)
    mkdirSync(place, { recursive: true })
    const listed = packet.items.map(({ flow, side, picture }) => {
      const one = questions.find(({ id }) => id === flow)
      const shot = `${String(one[side]).padStart(5, '0')}-${one.size}.png`
      copyFileSync(path.join(dir, 'pictures', side, shot), path.join(place, picture))
      return `- ${path.join(place, picture)}`
    })
    const answer = path.join(dir, 'answers', `${packet.name}.json`)
    writeFileSync(
      path.join(dir, `${packet.name}.txt`),
      `${BRIEF}\n${listed.join('\n')}\n\nWrite your answers with the Write tool to ${answer} as a JSON object from the picture's file name to {"asked": "…", "card": "…", "first": "…", "nothing": "…"}, one entry for each picture, then reply "done".\n`,
    )
  }
  writeFileSync(path.join(dir, 'key.json'), JSON.stringify({ questions, made }, null, 1))
  console.log(`${questions.length} questions, ${made.length} readers in ${dir}`)
}

const BRIEF = `You are looking at an app for the first time: a website where friends play the card game Magic: The Gathering.
You know how the card game works. You have never seen this app. Many cards here have made-up names ("Smoke Creature 3").

Each picture below is one moment at the table at which the app asks the player at the bottom something. Look at each
picture (use the Read tool on its path), find what the app asks, and say in one short sentence each:
1. "asked": what the player is asked to decide, as exactly as the picture lets you say it: what happens, to what, how many;
2. "card": the name of the card (or rule) the question comes from;
3. "first": what happens if the player presses the first button that answers the question (name the button); where
   there is none, what happens if they press the first card or option they may choose;
4. "nothing": what the player gets who wants none of it: which button that is and what happens then, or that they must
   choose.
Answer from the picture alone. Where the picture does not say it, write "unclear" and what is missing; do not guess, and
do not fill in what you remember of a real card. Do not look at any other file.
`

function judge() {
  const { questions, made } = JSON.parse(readFileSync(path.join(dir, 'key.json'), 'utf8'))
  const next = random(Number(options.seed) + 1)
  const all = made.flatMap((packet) => {
    const file = path.join(dir, 'answers', `${packet.name}.json`)
    if (!existsSync(file)) return []
    const answers = JSON.parse(readFileSync(file, 'utf8'))
    return packet.items
      .filter(({ picture }) => answers[picture] !== undefined)
      .map(({ flow, side, picture }) => ({ reader: packet.name, flow, side, ...answers[picture] }))
  })
  for (const { id, card, kind, text, options: asked } of questions) {
    const mixed = all
      .filter((one) => one.flow === id)
      .map((one) => [next(), one])
      .sort((a, b) => a[0] - b[0])
      .map(([, one]) => one)
    const { legal, from, ...rest } = asked
    const shown = {
      ...rest,
      ...(legal ? { legal: legal.length } : {}),
      ...(from ? { from: from.length } : {}),
    }
    writeFileSync(
      path.join(dir, 'judged', `${id}.txt`),
      `Card: ${card}\nKind of decision: ${kind}\nRules text that asks: ${text}\nThe decision: ${JSON.stringify(shown).slice(0, 900)}\nAnswers:\n${mixed
        .map(
          (one, index) =>
            `${index + 1}. ${JSON.stringify(Object.fromEntries(FIELDS.map((field) => [field, one[field]])))}`,
        )
        .join('\n')}\n`,
    )
    writeFileSync(
      path.join(dir, 'judged', `${id}.key.json`),
      JSON.stringify(mixed.map(({ reader, side }) => ({ reader, side }))),
    )
  }
  console.log(`${all.length} answers to ${questions.length} questions in ${path.join(dir, 'judged')}`)
}

function score() {
  const { questions } = JSON.parse(readFileSync(path.join(dir, 'key.json'), 'utf8'))
  const total = { a: { n: 0 }, b: { n: 0 } }
  const rows = []
  const marks = Object.assign(
    {},
    ...readdirSync(path.join(dir, 'judged'))
      .filter((file) => /^marks.*\.json$/u.test(file))
      .map((file) => JSON.parse(readFileSync(path.join(dir, 'judged', file), 'utf8'))),
  )
  for (const { id, card, size, was, is } of questions) {
    const key = JSON.parse(readFileSync(path.join(dir, 'judged', `${id}.key.json`), 'utf8'))
    const row = {
      id,
      card,
      size,
      was: was.question,
      is: is.question,
      a: 0,
      b: 0,
      na: 0,
      nb: 0,
      by: { a: {}, b: {} },
    }
    key.forEach(({ side }, index) => {
      const mark = marks[id]?.[String(index + 1)]
      if (mark === undefined) return
      total[side].n += 1
      row[`n${side}`] += 1
      row.by[side].unsaid = (row.by[side].unsaid ?? 0) + (mark.unsaid ?? 0)
      total[side].unsaid = (total[side].unsaid ?? 0) + (mark.unsaid ?? 0)
      for (const field of FIELDS) {
        const right = Number(mark[field]) === 1 ? 1 : 0
        total[side][field] = (total[side][field] ?? 0) + right
        row[side] += right
        row.by[side][field] = (row.by[side][field] ?? 0) + right
      }
    })
    rows.push(row)
  }
  const share = (side, field) =>
    `${Math.round((100 * (total[side][field] ?? 0)) / Math.max(1, total[side].n))} %`
  // The answers to one question hang together, so the interval is over the questions.
  const apart = (field, scale) => {
    const { mean, low, high } = interval(
      rows.map((row) => scale * ((row.by.b[field] ?? 0) / row.nb - (row.by.a[field] ?? 0) / row.na)),
    )
    const signed = (value) => `${value > 0 ? '+' : ''}${Number(value.toFixed(scale === 1 ? 2 : 1))}`
    return `${signed(mean)} (${signed(low)} to ${signed(high)})`
  }
  console.log(
    `| Said right | Before (${total.a.n}) | After (${total.b.n}) | After minus before, 95 % interval over the questions |\n|---|---|---|---|`,
  )
  for (const field of FIELDS)
    console.log(`| ${field} | ${share('a', field)} | ${share('b', field)} | ${apart(field, 100)} points |`)
  const unsaid = (side) => ((total[side].unsaid ?? 0) / Math.max(1, total[side].n)).toFixed(2)
  console.log(
    `| fields the reader says the app leaves out | ${unsaid('a')} | ${unsaid('b')} | ${apart('unsaid', 1)} |`,
  )
  console.log('\n| Question before | After | Right before | Right after | Size |\n|---|---|---|---|---|')
  const of = (sum, n) => `${sum}/${n * FIELDS.length}`
  for (const row of rows.sort((x, y) => y.b - y.a - (x.b - x.a)))
    console.log(
      `| ${row.card}: ${row.was} | ${row.is} | ${of(row.a, row.na)} | ${of(row.b, row.nb)} | ${row.size} |`,
    )
}

if (positionals[0] === 'prepare') prepare()
else if (positionals[0] === 'judge') judge()
else score()
