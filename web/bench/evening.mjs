/**
 * Whole games against bots at the live pace, played in the page as a person would: docs/ui-measure.md, An evening.
 *
 *   node web/bench/evening.mjs --ref <commit> --out <dir> [--only game-1,game-5] [--minutes 90] [--together 3]
 */
import { chromium } from '@playwright/test'
import { appendFileSync, existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { GAMES, HEIGHTS, KINDS, foesOf, tableOf } from './evening/decks.mjs'
import { Person } from './evening/person.mjs'
import { summary, write } from './evening/report.mjs'
import { LOOKS_AT, tell } from './evening/told.mjs'
import { places, watch } from './evening/watch.mjs'
import { build, describe, serve } from './lib/build.mjs'
import { readFrame } from './lib/frame.mjs'
import { Seat, kindOf, order } from './lib/table.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    out: { type: 'string' },
    only: { type: 'string' },
    minutes: { type: 'string', default: '90' },
    together: { type: 'string', default: '3' },
  },
})
if (options.ref === undefined || options.out === undefined)
  throw new Error('usage: node web/bench/evening.mjs --ref <commit> --out <dir>')
const out = path.resolve(options.out)
/** A picture is taken this often while the others play. */
const PICTURE_MS = 15_000
/** What the others did is looked at once it has come to rest, and two such pictures are at least this far apart. */
const RESTS_MS = 900
const LOOK_MS = 2500
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

/** The table as the page's seat sees it, folded from its own messages. */
function table(names) {
  return {
    names,
    objects: new Map(),
    turn: { number: 0, active: 0, step: 'Untap' },
    combat: { attackers: [] },
    stack: 0,
    players: undefined,
    take(view) {
      this.turn = view.turn
      this.combat = view.combat
      this.players = view.players
      this.stack = view.stack.count
    },
  }
}

/** What an answer had to choose from, in one number: how many answers a player could tell apart. */
function answersOf(kind, asked) {
  switch (kind) {
    case 'Priority':
      return (
        1 +
        asked.playable_lands.length +
        asked.castable.length +
        (asked.abilities?.length ?? 0) +
        (asked.faces?.length ?? 0)
      )
    case 'ChooseTargets':
      return asked.legal.length === asked.min && !asked.can_cancel
        ? 1
        : asked.legal.length + (asked.min === 0 ? 1 : 0)
    case 'ChooseCards':
      return asked.from.length === asked.min ? 1 : asked.from.length + 1
    case 'DeclareAttackers':
      return 1 + asked.attackers.length
    case 'DeclareBlockers':
      return 1 + asked.blockers.length
    case 'YesNo':
      return asked.only_no === true ? 1 : 2
    // Paying as the game laid it out: Confirm is the answer.
    case 'PayMana':
      return 1
    case 'ChooseOption':
      return asked.options?.length ?? 2
    default:
      return 2
  }
}

/** Whose object is on top of the stack, and its name: the one that came last. */
function onTop({ objects }) {
  const [top] = [...objects.values()].filter((one) => one.zone === 'Stack').toSorted((a, b) => b.id - a.id)
  return top === undefined ? undefined : { name: top.name, seat: top.controller }
}

/** The name of an event, public or hidden. */
function nameOf(event) {
  const [inside] = Object.values(event)
  return typeof inside === 'string' ? inside : Object.keys(inside)[0]
}

async function start(servers, game, table) {
  const body = JSON.stringify(order(table))
  const headers = { 'content-type': 'application/json' }
  const response = await fetch(`${servers.orders}/table`, { method: 'POST', headers, body })
  if (!response.ok) throw new Error(`no table for ${game.id}: ${await response.text()}`)
  const { game: id, tokens } = await response.json()
  const seat = new Seat(`${servers.server.replace('http', 'ws')}/ws/${id}/${tokens[0]}`, table.seats[0].name)
  seat.reply = () => undefined
  await seat.join(id, servers.protocol)
  seat.say({ type: 'Ready' })
  // The bots sit down and ready themselves: the game starts, and the page joins it at its opening hand.
  const began = new Promise((resolve, reject) => {
    seat.heard = ({ type }) => type === 'Decision' && resolve()
    setTimeout(() => reject(new Error(`${game.id} never began`)), 20_000)
  })
  await began
  seat.close()
  return `${servers.web}/game/${id}#seat=0&token=${tokens[0]}`
}

async function play(browser, servers, game) {
  const place = path.join(out, game.id)
  mkdirSync(path.join(place, 'pictures'), { recursive: true })
  const file = path.join(place, 'record.jsonl')
  writeFileSync(file, '')
  // Every message as it came and went, for `again.mjs`, which shows another version the same game.
  const frames = path.join(place, 'frames.jsonl')
  writeFileSync(frames, '')
  const keep = (way, payload) =>
    appendFileSync(frames, `${JSON.stringify({ t: Date.now(), way, text: String(payload) })}\n`)
  const note = (line) => appendFileSync(file, `${JSON.stringify({ t: Date.now(), ...line })}\n`)
  const touch = HEIGHTS[game.size] === 390 || game.size === 390
  const made = tableOf(game)
  const names = made.seats.map((seat) => seat.name)
  const context = await browser.newContext({
    viewport: { width: game.size, height: HEIGHTS[game.size] },
    hasTouch: touch,
    isMobile: touch,
    deviceScaleFactor: touch ? 2 : 1,
    colorScheme: 'dark',
    serviceWorkers: 'block',
  })
  await context.addInitScript(watch)
  const page = await context.newPage()
  const seen = table(names)
  seen.foes = foesOf(KINDS[game.kind](game.from))
  seen.shared = made.house_rules !== undefined
  let asked = null
  let ended = false
  let toLook = 0
  page.on('pageerror', (error) => note({ what: 'error', text: error.message }))
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      keep('out', payload)
      const message = JSON.parse(String(payload))
      if (message.type === 'Preview' || message.type === 'Join') return
      note({
        what: 'sent',
        type: message.type,
        answer: JSON.stringify(message.answer ?? message).slice(0, 200),
      })
      if (message.type.startsWith('Answer')) asked = null
    })
    socket.on('framereceived', ({ payload }) => {
      keep('in', payload)
      const message = readFrame(payload)
      if (message.type === 'Snapshot') {
        seen.take(message.state)
        seen.objects = new Map(message.state.objects.map((one) => [one.id, one]))
      } else if (message.type === 'Events') {
        seen.take(message.table)
        const old = new Map(message.gone.map((id) => [id, seen.objects.get(id)]))
        for (const id of message.gone) seen.objects.delete(id)
        for (const one of message.objects) seen.objects.set(one.id, one)
        note({
          what: 'events',
          turn: seen.turn.number,
          active: seen.turn.active,
          step: seen.turn.step,
          stack: seen.stack,
          events: message.events.map(nameOf),
          told: message.events.flatMap((event) => tell(event, seen, old)),
          bytes: String(payload).length,
        })
        if (message.events.some((event) => LOOKS_AT.has(nameOf(event)))) toLook = Date.now()
      } else if (message.type === 'Decision') {
        const [kind, asks] = kindOf(message.decision)
        asked = { id: message.id, kind, options: asks }
        note({
          what: 'asked',
          id: message.id,
          kind,
          turn: seen.turn.number,
          active: seen.turn.active,
          step: seen.turn.step,
          stack: seen.stack,
          top: onTop(seen),
          answers: answersOf(kind, asks),
          can: asks.can_act,
          text: message.asking?.question ?? asks.text ?? asks.wording ?? '',
          source: seen.objects.get(asks.source ?? asks.spell)?.name,
        })
      } else if (message.type === 'GameOver') {
        ended = true
        note({ what: 'over', result: message.result })
      } else if (message.type !== 'Forecast') {
        note({ what: message.type, text: JSON.stringify(message).slice(0, 160) })
      }
    })
  })
  const address = await start(servers, game, made)
  await page.goto(address)
  const person = new Person(page, seen, touch)
  const until = Date.now() + Number(options.minutes) * 60_000
  let shots = 0
  let shotAt = 0
  const picture = async (why) => {
    shots += 1
    shotAt = Date.now()
    const name = `${String(shots).padStart(4, '0')}-${why}.jpg`
    await page
      .screenshot({ path: path.join(place, 'pictures', name), type: 'jpeg', quality: 70 })
      .catch(() => undefined)
    note({ what: 'picture', name })
  }
  const drain = async () => {
    const lines = await page.evaluate(() => window.__evening.take()).catch(() => [])
    for (const line of lines) appendFileSync(file, `${JSON.stringify({ what: 'screen', ...line })}\n`)
  }
  let stuck = 0
  let answered = null
  while (Date.now() < until && !ended) {
    await drain()
    const question = asked
    const shown = question === null ? null : await person.current().catch(() => null)
    if (question === null || question.id === answered || shown !== String(question.id)) {
      if (toLook > shotAt && Date.now() - toLook > RESTS_MS && Date.now() - shotAt > LOOK_MS)
        await picture('look')
      else if (Date.now() - shotAt > PICTURE_MS) await picture('wait')
      await page.waitForTimeout(120)
      continue
    }
    const before = await page.evaluate(places)
    await picture(`${question.id}-${question.kind}`)
    person.presses = []
    const from = Date.now()
    const said = await person.answer(question).catch((error) => `failed: ${error.message.split('\n')[0]}`)
    note({
      what: 'answered',
      id: question.id,
      kind: question.kind,
      said,
      ms: Date.now() - from,
      presses: person.presses,
      before,
    })
    if (said === 'stuck' || said.startsWith('failed')) {
      stuck += 1
      await picture(`stuck-${question.kind}`)
      if (stuck > 25) throw new Error(`${game.id}: stuck at ${question.kind}`)
    }
  }
  await page.waitForTimeout(1500)
  await drain()
  await picture('end')
  note({ what: 'end', ended })
  await context.close()
  say(`${game.id} ${ended ? 'is over' : 'was stopped'} on turn ${seen.turn.number}; ${stuck} times stuck`)
}

const version = await describe(options.ref, undefined, { fast: true })
const servers = await serve(await build(version, say), { MTG_DWELL_MS: '250-700', MTG_BOT_THINKERS: '4' })
const browser = await chromium.launch({
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
})
try {
  mkdirSync(out, { recursive: true })
  const wanted = options.only?.split(',')
  const games = GAMES.filter((game) => wanted === undefined || wanted.includes(game.id))
  const queue = [...games]
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let game = queue.shift(); game !== undefined; game = queue.shift())
        await play(browser, servers, game).catch((error) => say(`${game.id}: ${error.message}`))
    }),
  )
  const found = games.map((game) => summary(path.join(out, game.id, 'record.jsonl'), game))
  writeFileSync(
    path.join(out, 'evening.json'),
    JSON.stringify({ commit: version.commit, games: found }, null, 1),
  )
  writeFileSync(path.join(out, 'evening.md'), write([{ label: options.ref, games: found }]))
  say(`${out}/evening.md`)
} finally {
  await browser.close()
  servers.stop()
}
