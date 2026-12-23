/**
 * Fresh readers: `prepare` makes the packets (pictures and goals, nothing else) from a run, `score` holds the answers
 * against the run and writes them into its report (docs/ui-measure.md, Readers).
 */
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { packets, scoreAll } from './lib/readers.mjs'
import { write } from './lib/report.mjs'

const { positionals, values: options } = parseArgs({
  allowPositionals: true,
  options: {
    run: { type: 'string' },
    readers: { type: 'string', default: '8' },
    packet: { type: 'string', default: '10' },
    seed: { type: 'string', default: '1' },
  },
})
if (options.run === undefined) throw new Error('usage: node web/bench/readers.mjs prepare|score --run <dir>')
const dir = path.resolve(options.run)
const run = JSON.parse(readFileSync(path.join(dir, 'run.json'), 'utf8'))
const readers = path.join(dir, 'readers')

const BRIEF = `You are looking at an app for the first time: a website where friends play the card game Magic: The Gathering.
You know the card game. You have never seen this app and know nothing about how it works.

For each picture listed below: look at the picture (use the Read tool on its path), read the goal, and say
1. "x" and "y": the one place you would press first to reach the goal, in pixels of the picture (it is 1400 wide and 900 high);
2. "what": what is at that place, in a few words;
3. "asks": in one sentence, what this screen is asking or offering you to do right now.
Answer from the picture alone, as somebody who sees it for the first time. Do not look at any other file.
`

if (positionals[0] === 'prepare') {
  rmSync(readers, { recursive: true, force: true })
  mkdirSync(path.join(readers, 'answers'), { recursive: true })
  const sides = run.versions.map((_, index) => 'ab'[index])
  const size = run.sizes[0].name
  const start = (flow, side) => path.join(dir, 'pictures', `${flow}-${size}-${side}-start.png`)
  const shown = run.flows.filter((flow) => sides.every((side) => existsSync(start(flow.id, side))))
  const made = packets(
    shown.map((flow) => flow.id),
    sides,
    { readers: Number(options.readers), packet: Number(options.packet), seed: Number(options.seed) },
  )
  for (const packet of made) {
    const place = path.join(readers, packet.name)
    mkdirSync(place)
    const lines = packet.items.map(({ flow, side, picture }) => {
      copyFileSync(start(flow, side), path.join(place, picture))
      return `- ${path.join(place, picture)}\n  Goal: ${shown.find((one) => one.id === flow).goal}`
    })
    const answer = path.join(readers, 'answers', `${packet.name}.json`)
    const last = `\nWrite your answers with the Write tool to ${answer} as a JSON object from the picture's file name to {"x": …, "y": …, "what": "…", "asks": "…"}, one entry for each picture, then reply "done".\n`
    writeFileSync(path.join(readers, `${packet.name}.txt`), `${BRIEF}\n${lines.join('\n')}\n${last}`)
  }
  writeFileSync(path.join(readers, 'key.json'), JSON.stringify(made))
  console.log(`${made.length} packets of up to ${options.packet} pictures in ${readers}`)
} else {
  const key = JSON.parse(readFileSync(path.join(readers, 'key.json'), 'utf8'))
  const answers = Object.fromEntries(
    readdirSync(path.join(readers, 'answers')).map((file) => [
      path.basename(file, '.json'),
      JSON.parse(readFileSync(path.join(readers, 'answers', file), 'utf8')),
    ]),
  )
  const { flows, readings } = scoreAll(run, key, answers)
  writeFileSync(path.join(dir, 'readers.json'), JSON.stringify({ flows, readings }, null, 1))
  writeFileSync(path.join(dir, 'report.md'), write(run, flows))
  const missing = key.filter((packet) => answers[packet.name] === undefined).length
  const fewest = Math.min(
    ...Object.values(flows).flatMap((sides) => Object.values(sides).map((one) => one.click.n)),
  )
  console.log(
    `${readings.length} readings, at least ${fewest} for each flow and version, ${missing} packets unanswered`,
  )
}
