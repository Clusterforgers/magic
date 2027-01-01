/**
 * A seat at a table in a page: its messages folded into what the seat sees, the record of everything that came and went,
 * and a plain player who answers until the game is over. What an evening and the other ways to play share.
 */
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { readFrame } from '../lib/frame.mjs'
import { kindOf } from '../lib/table.mjs'
import { Person } from './person.mjs'
import { LOOKS_AT, tell } from './told.mjs'
import { places } from './watch.mjs'

/** A picture is taken this often while the others play. */
const PICTURE_MS = 15_000
/** What the others did is looked at once it has come to rest, and two such pictures are at least this far apart. */
const RESTS_MS = 900
const LOOK_MS = 2500

/** The table as the page's seat sees it, folded from its own messages. */
function table({ names, me, foes, shared }) {
  return {
    names,
    me,
    foes,
    shared,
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

/**
 * Follows the seat `who.me` of `who.names` on `page` into `place`; the page has `watch` as its first script and is opened
 * by the caller afterwards. `who.foes` are the seats across, `who.shared` says that the team shares its turns.
 */
export class Seated {
  constructor(page, who, touch, place) {
    mkdirSync(path.join(place, 'pictures'), { recursive: true })
    this.page = page
    this.place = place
    this.file = path.join(place, 'record.jsonl')
    writeFileSync(this.file, '')
    // Every message as it came and went, for `again.mjs`, which shows another version the same game.
    this.frames = path.join(place, 'frames.jsonl')
    writeFileSync(this.frames, '')
    this.seen = table(who)
    this.person = new Person(page, this.seen, touch)
    this.asked = null
    this.ended = false
    this.toLook = 0
    this.shots = 0
    this.shotAt = 0
    this.stuck = 0
    page.on('pageerror', (error) => this.note({ what: 'error', text: error.message }))
    page.on('websocket', (socket) => {
      socket.on('framesent', ({ payload }) => this.sent(payload))
      socket.on('framereceived', ({ payload }) => this.received(payload))
    })
  }

  note(line) {
    appendFileSync(this.file, `${JSON.stringify({ t: Date.now(), ...line })}\n`)
  }

  keep(way, payload) {
    appendFileSync(this.frames, `${JSON.stringify({ t: Date.now(), way, text: String(payload) })}\n`)
  }

  sent(payload) {
    this.keep('out', payload)
    const message = JSON.parse(String(payload))
    if (message.type === 'Preview' || message.type === 'Join') return
    this.note({
      what: 'sent',
      type: message.type,
      answer: JSON.stringify(message.answer ?? message).slice(0, 200),
    })
    if (message.type.startsWith('Answer')) this.asked = null
  }

  received(payload) {
    this.keep('in', payload)
    const { seen } = this
    const message = readFrame(payload)
    if (message.type === 'Snapshot') {
      seen.take(message.state)
      seen.objects = new Map(message.state.objects.map((one) => [one.id, one]))
    } else if (message.type === 'Events') {
      seen.take(message.table)
      const old = new Map(message.gone.map((id) => [id, seen.objects.get(id)]))
      for (const id of message.gone) seen.objects.delete(id)
      for (const one of message.objects) seen.objects.set(one.id, one)
      this.note({
        what: 'events',
        turn: seen.turn.number,
        active: seen.turn.active,
        step: seen.turn.step,
        stack: seen.stack,
        events: message.events.map(nameOf),
        told: message.events.flatMap((event) => tell(event, seen, old)),
        bytes: String(payload).length,
      })
      if (message.events.some((event) => LOOKS_AT.has(nameOf(event)))) this.toLook = Date.now()
    } else if (message.type === 'Decision') {
      const [kind, asks] = kindOf(message.decision)
      this.asked = { id: message.id, kind, options: asks }
      this.note({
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
      this.ended = true
      this.note({ what: 'over', result: message.result })
    } else if (message.type !== 'Forecast') {
      this.note({ what: message.type, text: JSON.stringify(message).slice(0, 160) })
    }
  }

  async picture(why) {
    this.shots += 1
    this.shotAt = Date.now()
    const name = `${String(this.shots).padStart(4, '0')}-${why}.jpg`
    await this.page
      .screenshot({ path: path.join(this.place, 'pictures', name), type: 'jpeg', quality: 70 })
      .catch(() => undefined)
    this.note({ what: 'picture', name })
  }

  async drain() {
    const lines = await this.page.evaluate(() => window.__evening.take()).catch(() => [])
    for (const line of lines) appendFileSync(this.file, `${JSON.stringify({ what: 'screen', ...line })}\n`)
  }

  /** Answers every question until the game is over or `until` has come. */
  async play(until) {
    const { page, person } = this
    while (Date.now() < until && !this.ended) {
      await this.drain()
      const question = this.asked
      const shown = question === null ? null : await person.current().catch(() => null)
      if (question === null || shown !== String(question.id)) {
        const rested = this.toLook > this.shotAt && Date.now() - this.toLook > RESTS_MS
        if (rested && Date.now() - this.shotAt > LOOK_MS) await this.picture('look')
        else if (Date.now() - this.shotAt > PICTURE_MS) await this.picture('wait')
        await page.waitForTimeout(120)
        continue
      }
      const before = await page.evaluate(places)
      await this.picture(`${question.id}-${question.kind}`)
      person.presses = []
      const from = Date.now()
      const said = await person.answer(question).catch((error) => `failed: ${error.message.split('\n')[0]}`)
      this.note({
        what: 'answered',
        id: question.id,
        kind: question.kind,
        said,
        ms: Date.now() - from,
        presses: person.presses,
        before,
      })
      if (said === 'stuck' || said.startsWith('failed')) {
        this.stuck += 1
        await this.picture(`stuck-${question.kind}`)
        if (this.stuck > 25) throw new Error(`stuck at ${question.kind}`)
      }
    }
    await page.waitForTimeout(1500)
    await this.drain()
    await this.picture('end')
    this.note({ what: 'end', ended: this.ended })
  }
}
