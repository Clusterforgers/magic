/** Real server games made to order: a table from named cards, and the seats around the player's. */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { readFrame } from './frame.mjs'

/** How long a lead may take: a wave of tokens takes the unoptimised engine of the bench its time. */
const LEAD_MS = 40_000

const ROOT = path.resolve(import.meta.dirname, '../../..')
const CORPUS = path.join(ROOT, 'crates/mtg-cards/tests/fixtures/corpus')
const EXTRA = path.join(import.meta.dirname, '../cards.jsonl')

/** The file name of a card in the corpus, as `mtg_cards::load::slug` writes it. */
export const slug = (name) =>
  name
    .normalize('NFD')
    .replace(/[\u0300-\u036f'’]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_|_$/g, '')

/** The Scryfall record of `name`: the corpus fixture, else a line of `cards.jsonl`. */
export function record(name) {
  try {
    return JSON.parse(readFileSync(path.join(CORPUS, `${slug(name)}.json`), 'utf8'))
  } catch {
    const extra = readFileSync(EXTRA, 'utf8')
      .split('\n')
      .filter((line) => line.trim() !== '')
      .map((line) => JSON.parse(line))
      .find((card) => card.name === name)
    if (extra === undefined) throw new Error(`no record of the card ${name}`)
    return extra
  }
}

/** `['Island*3', 'Serra Angel']` with every `*n` written out. */
export const spread = (names = []) =>
  names.flatMap((one) => {
    if (typeof one !== 'string') return [one]
    const [, name, count] = /^(.*?)(?:\*(\d+))?$/.exec(one) ?? []
    return Array.from({ length: Number(count ?? 1) }, () => name)
  })

/** The players of a table whose flow names none, by seat. */
const NAMES = ['You', 'Bo', 'Cy', 'Di', 'Eli', 'Fay']

const permanent = (one) => (typeof one === 'string' ? { card: one } : one)

/** The body `POST /table` takes for a flow's `table` (`flows/table.mjs`). */
export function order(table) {
  const seats = table.seats.map((seat, index) => ({
    name: seat.name ?? NAMES[index],
    ...(seat.life === undefined ? {} : { life: seat.life }),
    hand: spread(seat.hand),
    battlefield: spread(seat.battlefield).map(permanent),
    graveyard: spread(seat.graveyard),
    library: spread(seat.library ?? ['Wastes*20']),
    commanders: spread(seat.commanders),
    ...(seat.boss === undefined ? {} : { boss: seat.boss }),
    ...(seat.bot === undefined ? {} : { bot: seat.bot }),
  }))
  const names = new Set(
    seats.flatMap((seat) => [
      ...seat.hand,
      ...seat.battlefield.map((one) => one.card),
      ...seat.graveyard,
      ...seat.library,
      ...seat.commanders,
    ]),
  )
  return {
    seed: table.seed ?? 7,
    format: table.format ?? 'normal',
    ...(table.house_rules === undefined ? {} : { house_rules: table.house_rules }),
    ...(table.shuffled === true ? { shuffled: true } : {}),
    ...(table.opening === true ? {} : { at: table.at ?? [5, 0, 'Main1'] }),
    seats,
    cards: [...names].map(record),
  }
}

/** The kind of a decision and its options. */
export const kindOf = (decision) => Object.entries(decision.kind)[0]

const FIRST_DEFENDER = (option) => option.defenders[0]

/** What a seat with no line for a question answers: keep, pass, no attack, no block, the fewest choices. */
function quiet(kind, options) {
  switch (kind) {
    case 'Mulligan':
      return { Mulligan: 'Keep' }
    case 'Priority':
      return { Priority: 'Pass' }
    case 'DeclareAttackers':
      return { DeclareAttackers: [] }
    case 'DeclareBlockers':
      return { DeclareBlockers: [] }
    case 'PayMana':
      return { PayMana: 'Auto' }
    case 'YesNo':
      return { YesNo: false }
    case 'P170aAssignSectors':
      return { P170aAssignSectors: options.creatures.map((id) => [id, 'Alpha']) }
    case 'Discard':
      return { Discard: options.hand.slice(0, options.count) }
    default:
      throw new Error(`the seat across has no answer to ${kind}; give the flow a line for it`)
  }
}

/** One seat over its own socket: it readies, answers by the flow's `lines` and holds the newest view of the table. */
export class Seat {
  /** `until` (`{kind, step, own, turn}`; `own` in the turn of your seat, `turn` not before that one, `step` one or a list of them) names the question this seat leaves to the page. */
  constructor(url, name, lines = [], until = undefined) {
    this.name = name
    this.lines = [...lines]
    this.until = until
    this.left = new Promise((resolve) => {
      this.leave = resolve
    })
    this.view = null
    this.failure = null
    this.waiting = []
    this.asked = null
    this.socket = new WebSocket(url)
    this.open = new Promise((resolve, reject) => {
      this.socket.addEventListener('open', resolve)
      this.socket.addEventListener('error', () => reject(new Error(`${name}: no socket at ${url}`)))
    })
    this.socket.addEventListener('message', (event) => this.hear(readFrame(event.data)))
  }

  say(message) {
    this.socket.send(JSON.stringify(message))
  }

  async join(game, version) {
    await this.open
    this.say({ type: 'Join', protocol_version: version, game, name: this.name })
  }

  hear(message) {
    if (message.type === 'Welcome') this.welcome = message
    this.heard?.(message)
    if (message.type === 'Snapshot') {
      this.view = message.state
      for (const resolve of this.waiting.splice(0)) resolve(this.view)
      if (this.asked !== null) this.reply()
    } else if (message.type === 'Decision') {
      // The view is asked for first: a line names cards, and the snapshot that comes back repeats the question.
      if (this.asked?.id === message.id || this.answered === message.id) return
      this.asked = message
      this.say({ type: 'Resync' })
    } else if (message.type === 'Error') {
      this.failure ??= `${this.name}: ${message.message}`
    }
  }

  /** The id of the object called `name` among `ids`. */
  named(name, ids) {
    return ids.find((id) => this.view.objects.some((object) => object.id === id && object.name === name))
  }

  reply() {
    const { id, decision } = this.asked
    const [kind, options] = kindOf(decision)
    const { until } = this
    const turn = this.view.turn
    const there = until?.step === undefined || [until.step].flat().includes(turn.step)
    const late = until?.turn === undefined || turn.number >= until.turn
    if (until?.kind === kind && there && late && (until.own !== true || turn.active === 0)) {
      this.leave()
      return
    }
    this.asked = null
    this.answered = id
    const at = this.lines.findIndex((line) => line.on === kind)
    let answer
    try {
      if (at >= 0) answer = this.lines[at].answer(options, this)
      if (answer !== undefined && this.lines[at].again !== true) this.lines.splice(at, 1)
      this.say({ type: 'Answer', decision: id, answer: answer ?? quiet(kind, options) })
    } catch (error) {
      this.failure ??= error.message
    }
  }

  /** The table as this seat sees it now. */
  look() {
    const seen = new Promise((resolve) => this.waiting.push(resolve))
    this.say({ type: 'Resync' })
    return seen
  }

  close() {
    this.socket.close()
  }
}

/** Lines a flow gives the seat across. */
export const attackWith = (...names) => ({
  on: 'DeclareAttackers',
  answer: (options, seat) => {
    const free = [...options.attackers]
    return {
      DeclareAttackers: names.map((name) => {
        const id = seat.named(
          name,
          free.map((option) => option.object),
        )
        const [option] = free.splice(
          free.findIndex((one) => one.object === id),
          1,
        )
        return [id, FIRST_DEFENDER(option)]
      }),
    }
  },
})

/** Attacks the first player it may with every creature. */
export const attackAll = {
  on: 'DeclareAttackers',
  answer: (options) => ({
    DeclareAttackers: options.attackers.map((option) => [option.object, FIRST_DEFENDER(option)]),
  }),
}

/** Attacks seat `player` with every creature that may. */
export const attackSeat = (player) => ({
  on: 'DeclareAttackers',
  answer: (options) => ({
    DeclareAttackers: options.attackers.flatMap((option) => {
      const seat = option.defenders.find((one) => one.Player === player)
      return seat === undefined ? [] : [[option.object, seat]]
    }),
  }),
})

/** Blocks the first attacker with every creature that may. */
export const blockAll = {
  on: 'DeclareBlockers',
  answer: (options) => ({
    DeclareBlockers: options.blockers.map((option) => [option.object, option.can_block[0]]),
  }),
}

export const targetsOf = (targets) =>
  targets.map((target) => ({
    on: 'ChooseTargets',
    answer: (options, seat) => {
      const legal = options.legal.find((one) =>
        typeof target === 'number'
          ? one.Player === target
          : one.Object !== undefined && seat.named(target, [one.Object.id]) !== undefined,
      )
      return { ChooseTargets: { Targets: [legal] } }
    },
  }))

/** Casts the card called `name` as soon as it may, at these targets: a card's name or a seat. */
export const castAt = (name, ...targets) => [
  {
    on: 'Priority',
    answer: (options, seat) => {
      const id = seat.named(name, options.castable)
      return id === undefined ? undefined : { Priority: { CastSpell: id } }
    },
  },
  ...targetsOf(targets),
]

/** Activates the ability `index` of the permanent called `name`, at these targets. */
export const activate = (name, index, ...targets) => [
  {
    on: 'Priority',
    answer: (options, seat) => {
      const id = seat.named(
        name,
        (options.abilities ?? []).map((one) => one.object),
      )
      const ability = (options.abilities ?? []).filter((one) => one.object === id)[index]
      return ability === undefined ? undefined : { Priority: { Activate: ability } }
    },
  },
  ...targetsOf(targets),
]

/** Says yes to every question of an effect. */
export const always = { on: 'YesNo', again: true, answer: () => ({ YesNo: true }) }

/** Aims every trigger at the newest permanent called `name`. */
export const aimAtNewest = (name) => ({
  on: 'ChooseTargets',
  again: true,
  answer: (options, seat) => {
    const named = options.legal.filter((one) => one.Object !== undefined && seat.named(name, [one.Object.id]))
    return { ChooseTargets: { Targets: [named.toSorted((a, b) => b.Object.id - a.Object.id)[0]] } }
  },
})

/** Chooses the cards called `names` where cards are asked for. */
export const choose = (...names) => ({
  on: 'ChooseCards',
  answer: (options, seat) => ({ ChooseCards: names.map((name) => seat.named(name, options.from)) }),
})

/** Starts the flow's game on `version`'s server; the seats across are at the table and seat 0 has pressed Ready. */
export async function seatGame(servers, flow) {
  const body = JSON.stringify(order(flow.table))
  const headers = { 'content-type': 'application/json' }
  const response = await fetch(`${servers.orders}/table`, { method: 'POST', headers, body })
  if (!response.ok) throw new Error(`no table for ${flow.id}: ${await response.text()}`)
  const { game, tokens } = await response.json()
  const socketOf = (seat) => `${servers.server.replace('http', 'ws')}/ws/${game}/${tokens[seat]}`
  const across = tokens.slice(1).map((_, index) => {
    const seat = index + 1
    return new Seat(socketOf(seat), flow.table.seats[seat].name ?? NAMES[seat], flow.across?.[seat])
  })
  // The player's own seat readies here and plays the flow's lead, if it has one; the page takes it from there.
  const mine = new Seat(socketOf(0), 'You', flow.lead?.lines, flow.lead?.until)
  if (flow.lead === undefined) mine.reply = () => undefined
  for (const seat of [...across, mine]) {
    await seat.join(game, servers.protocol)
    for (const stop of seat === mine ? (flow.stops ?? []) : [])
      seat.say({ type: 'SetStop', side: stop[0], step: stop[1], on: true, keep: true })
    seat.say({ type: 'Ready' })
  }
  if (flow.lead === undefined) await mine.look()
  else {
    const late = new Promise((resolve) => setTimeout(() => resolve('late'), LEAD_MS))
    if ((await Promise.race([mine.left, late])) === 'late')
      throw new Error(
        `the lead of ${flow.id} never came to ${flow.lead.until.kind}: ${mine.failure ?? across.map((seat) => seat.failure).find(Boolean) ?? mine.asked?.decision ?? 'nothing asked'}`,
      )
  }
  // A flow that watches keeps your seat at its question, so the table stands still under the watcher.
  if (flow.watch !== true) mine.close()
  return {
    url: `${servers.web}/game/${game}#seat=0&token=${tokens[0]}`,
    watch: `${servers.web}/watch/${game}`,
    across: flow.watch === true ? [...across, mine] : across,
    mine,
  }
}

/**
 * What a watcher sees of `message`, which a seat got: no seat, no question, and that seat's hand only from its own side
 * (`side`; the table's, with no hand, by default). Null for what is the seat's own.
 */
export function watched(message, seats, side = null) {
  const table = (view) => ({
    ...view,
    viewer: side ?? seats,
    spectator: true,
    players: view.players.map((player) =>
      player.seat === side ? player : { ...player, hand: { ...player.hand, cards: null } },
    ),
  })
  const seen = (objects) => (side === null ? objects.filter((object) => object.zone !== 'Hand') : objects)
  switch (message.type) {
    case 'Welcome':
      return { ...message, player: seats }
    case 'Snapshot':
      return { ...message, state: { ...table(message.state), objects: seen(message.state.objects) } }
    case 'Events':
      return { ...message, table: table(message.table), objects: seen(message.objects) }
    case 'GameOver':
      return message
    default:
      return null
  }
}

/**
 * Shows a watching page what `seat` sees, less what is the seat's own. A page that asks to change sides
 * (`docs/watching.md`) starts beside `seat` and is shown what each of `others` sees from there on.
 */
export function bridge(seat, socket, others = []) {
  const seats = seat.view.players.length
  const all = [seat, ...others]
  let from = seat
  const sit = (next, side) => {
    from.heard = undefined
    from = next
    socket.send(JSON.stringify(side === null ? { type: 'Watching' } : { type: 'Watching', side }))
    next.heard = (message) => {
      const told = watched(message, seats, side)
      if (told !== null) socket.send(JSON.stringify(told))
    }
    void next.look()
  }
  socket.onMessage((text) => {
    const message = JSON.parse(String(text))
    // A page of before sides were chosen drops the word about where it sits, and is shown the first player's too.
    if (message.type === 'Join') {
      socket.send(JSON.stringify(watched(seat.welcome, seats)))
      sit(seat, seat.view.viewer)
    } else if (message.type === 'WatchFrom') {
      const side = message.side === 'Table' ? null : message.side.Player
      sit(all.find((one) => one.view?.viewer === side) ?? seat, side)
    }
  })
}
