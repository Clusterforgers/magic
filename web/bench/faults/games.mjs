/**
 * Plays whole games on the built client as a person in a hurry and looks at every question for what a script can tell is
 * wrong (docs/ui-measure.md, Faults).
 *
 *   node web/bench/faults.mjs --ref <commit> --out <dir> [--only duel-1400,giant-390] [--minutes 3] [--calm]
 */
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { HEIGHTS, KINDS, foesOf, tableOf } from '../evening/decks.mjs'
import { Person } from '../evening/person.mjs'
import { readFrame } from '../lib/frame.mjs'
import { Seat, kindOf, order } from '../lib/table.mjs'
import { listen, look, noticed } from './look.mjs'
import { differs, shown } from './state.mjs'

/** A row of numbers from 0 to 1 that a seed gives again. */
export const random = (seed) => () => {
  seed = (seed * 1664525 + 1013904223) % 4294967296
  return seed / 4294967296
}

/** One kind of finding: where it stands and what a card or player is called do not make it another. */
export const keyOf = (kind, text) =>
  `${kind}: ${text
    .replace(/base-ui-\S+|_r_\w+_/g, '#')
    .replace(/ ?"[^"]*"/g, ['look', 'focus lost'].includes(kind) ? '' : '$&')
    .replace(/(seat )?-?\b\d+(\.\d+)?/g, 'N')}`

/** The findings of a run, each kind once with where it was met. */
export class Findings {
  constructor(out) {
    this.out = out
    this.kinds = new Map()
    this.shots = 0
    mkdirSync(out, { recursive: true })
  }

  /** Takes a finding down; true when no other of its kind was. */
  add(kind, text, where) {
    const key = keyOf(kind, text)
    const at = this.kinds.get(key) ?? { count: 0, where: [], text }
    at.count += 1
    if (at.where.length < 5) at.where.push(where)
    this.kinds.set(key, at)
    return at.count === 1
  }

  /** A picture for the kinds that have none yet. */
  async picture(page) {
    if (this.shots >= 300) return
    this.shots += 1
    const name = `${String(this.shots).padStart(3, '0')}.png`
    await page.screenshot({ path: path.join(this.out, name) }).catch(() => undefined)
    for (const at of this.kinds.values()) at.shot ??= name
  }

  write() {
    const lines = [...this.kinds]
      .toSorted((a, b) => b[1].count - a[1].count)
      .map(([key, at]) =>
        [at.count, key, at.text.slice(0, 200), at.shot ?? '', at.where.join(' | ')].join('\t'),
      )
    writeFileSync(path.join(this.out, 'found.tsv'), `${lines.join('\n')}\n`)
    return lines.length
  }
}

/** A person who presses at once, now and then twice. */
export class Hurried extends Person {
  constructor(page, table, touch, next, calm) {
    super(page, table, touch)
    this.next = next
    this.calm = calm
  }

  look() {
    return 80
  }

  async at(x, y) {
    const { page } = this
    const twice = !this.calm && this.next() < 0.12
    if (this.touch) {
      await page.touchscreen.tap(x, y)
      if (twice) await page.touchscreen.tap(x, y)
    } else {
      await page.mouse.move(x, y, { steps: 2 })
      await page.mouse.click(x, y, { clickCount: twice ? 2 : 1 })
    }
    await page.waitForTimeout(110)
  }
}

/** The table as the page's seat sees it, folded from its own messages. */
export class Fold {
  constructor(names) {
    this.names = names
    this.objects = new Map()
    this.turn = { number: 0, active: 0, step: 'Untap' }
    this.combat = { attackers: [] }
    this.stack = 0
    this.asked = null
    this.ended = false
    this.heardAt = 0
    this.sentAt = 0
  }

  take(view) {
    this.viewer = view.viewer
    this.turn = view.turn
    this.combat = view.combat
    this.players = view.players
    this.stack = view.stack.count
    this.stage = view.stage
    // A seat the server passes for hears no more of its question.
    if (this.asked?.kind === 'Priority' && view.priority?.holder !== view.viewer) this.asked = null
  }

  hear(message) {
    if (message.type === 'Forecast' || message.type === 'Pong') return
    this.heardAt = Date.now()
    if (message.type === 'Snapshot') {
      this.take(message.state)
      this.objects = new Map(message.state.objects.map((one) => [one.id, one]))
    } else if (message.type === 'Events') {
      this.take(message.table)
      for (const id of message.gone) this.objects.delete(id)
      for (const one of message.objects) this.objects.set(one.id, one)
    } else if (message.type === 'Decision') {
      const [kind, options] = kindOf(message.decision)
      this.asked = { id: message.id, kind, options }
    } else if (message.type === 'GameOver') this.ended = true
  }

  say(message) {
    if (!message.type.startsWith('Answer')) return
    this.sentAt = Date.now()
    this.asked = null
  }
}

/** Starts a table and gives the address of the person's seat. */
async function start(servers, made) {
  const response = await fetch(`${servers.orders}/table`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(order(made)),
  })
  if (!response.ok) throw new Error(`no table: ${await response.text()}`)
  const { game, tokens } = await response.json()
  const seat = new Seat(`${servers.server.replace('http', 'ws')}/ws/${game}/${tokens[0]}`, made.seats[0].name)
  seat.reply = () => undefined
  const began = new Promise((resolve, reject) => {
    seat.heard = ({ type }) => type === 'Decision' && resolve()
    setTimeout(() => reject(new Error('the game never began')), 20_000)
  })
  await seat.join(game, servers.protocol)
  seat.say({ type: 'Ready' })
  await began
  seat.close()
  return `${servers.web}/game/${game}#seat=0&token=${tokens[0]}`
}

/** What a hurried person does between two answers: each leaves the game as it was. */
const DEEDS = {
  async reload({ page, person }) {
    await page.reload()
    await page.waitForSelector('[data-slot="table-grid"], #over-title', { timeout: 15_000 })
    person.pages += 1
  },
  async 'lose the connection'({ page }) {
    await page.evaluate(() => window.__sockets.at(-1)?.close())
    await page.waitForTimeout(300)
  },
  async turn({ page, size }) {
    await page.setViewportSize({ width: size.height, height: size.width })
    await page.waitForTimeout(700)
  },
  async 'turn back'({ page, size }) {
    await page.setViewportSize(size)
    await page.waitForTimeout(700)
  },
  async 'zoom to 200 %'({ page, size }) {
    if (size.width < 1000) return
    await page.setViewportSize({ width: size.width / 2, height: size.height / 2 })
    await page.waitForTimeout(700)
  },
  async leave({ page }) {
    await page.locator('a[aria-label^="Magic"]').first().click({ timeout: 1500 })
    await page.waitForTimeout(500)
    await page.goBack()
    await page.waitForSelector('[data-slot="table-grid"], #over-title', { timeout: 15_000 })
  },
  async 'open a pile'({ page, next }) {
    const piles = page.locator('section[data-seat] button[aria-label*="opens the list"]')
    const count = await piles.count()
    if (count > 0) await piles.nth(Math.floor(next() * count)).click({ timeout: 800 })
    await page.waitForTimeout(350)
    return 'close'
  },
  async 'open the menu'({ page }) {
    await page.locator('button[aria-label="Table menu"]').click({ timeout: 800 })
    await page.waitForTimeout(350)
    return 'close'
  },
  async 'open the stops'({ page }) {
    await page.locator('[data-slot="stops-button"]').click({ timeout: 800 })
    await page.waitForTimeout(350)
    return 'close'
  },
  async 'open the side'({ page, next }) {
    const sheet = page.locator('button[aria-label^="Commands, log"]')
    if (await sheet.isVisible()) await sheet.click({ timeout: 800 })
    const tabs = page.locator('[role="tab"]:visible')
    const count = await tabs.count()
    if (count > 0) await tabs.nth(Math.floor(next() * count)).click({ timeout: 800 })
    await page.waitForTimeout(350)
    return 'close'
  },
  async 'read a card'({ page, next }) {
    const cards = page.locator('[data-battlefield-seat] button[data-object-id]:visible')
    const count = await cards.count()
    if (count > 0) await cards.nth(Math.floor(next() * count)).hover({ timeout: 800 })
    await page.keyboard.press('r')
    await page.waitForTimeout(300)
    return 'close'
  },
  async 'press a command'({ page, next }) {
    const sheet = page.locator('button[aria-label^="Commands, log"]')
    if (await sheet.isVisible()) await sheet.click({ timeout: 800 })
    await page.getByRole('tab', { name: /^Commands/ }).click({ timeout: 800 })
    const rows = page.getByRole('region', { name: 'Commands' }).locator('button:visible')
    await rows.nth(Math.floor(next() * (await rows.count()))).click({ timeout: 800 })
    await page.waitForTimeout(350)
    const more = page.getByRole('region', { name: 'Commands' }).locator('button:enabled:visible')
    const count = await more.count()
    if (count > 0) await more.nth(Math.floor(next() * count)).click({ timeout: 800 })
    await page.waitForTimeout(350)
    return 'close'
  },
  async 'go back a step'({ page }) {
    await page
      .getByRole('button', { name: /^Back to / })
      .first()
      .click({ timeout: 800 })
    await page.waitForTimeout(600)
  },
  async 'say an emoji'({ page, next }) {
    const sheet = page.locator('button[aria-label^="Commands, log"]')
    if (await sheet.isVisible()) await sheet.click({ timeout: 800 })
    await page.getByRole('tab', { name: /^Chat/ }).click({ timeout: 800 })
    await page.getByRole('button', { name: /^Emoji/ }).click({ timeout: 800 })
    const signs = page.locator(
      '[data-slot="composer"] [role="gridcell"]:visible, [data-slot="emoji-picker"] button:visible',
    )
    await page.waitForTimeout(500)
    const count = await signs.count()
    if (count > 0) await signs.nth(Math.floor(next() * count)).click({ timeout: 800 })
    await page.keyboard.press('Enter')
    await page.waitForTimeout(350)
    return 'close'
  },
  async 'press keys'({ page }) {
    for (const key of ['Tab', 'Tab', 'ArrowRight', 'v', 'v', 'a']) await page.keyboard.press(key)
    await page.waitForTimeout(150)
  },
}

/** Plays one game to its end or to `until`, looking at each question. */
export async function play(browser, servers, game, findings, { until, calm, theme, deeds, looks = 1 }) {
  const made = tableOf(game)
  const size = { width: game.size, height: HEIGHTS[game.size] }
  const touch = Math.min(size.width, size.height) < 400
  const context = await browser.newContext({
    viewport: size,
    hasTouch: touch,
    isMobile: touch,
    colorScheme: theme,
    serviceWorkers: 'block',
  })
  await context.addInitScript(() => {
    const Socket = window.WebSocket
    window.__sockets = []
    window.WebSocket = class extends Socket {
      constructor(...given) {
        super(...given)
        window.__sockets.push(this)
      }
    }
  })
  const page = await context.newPage()
  const next = random(game.seed * 31 + size.width)
  const table = new Fold(made.seats.map((seat) => seat.name))
  table.foes = foesOf(KINDS[game.kind](game.from))
  table.shared = made.house_rules !== undefined
  let doing = 'opened'
  const trail = path.join(findings.out, `${game.id}.trail`)
  writeFileSync(trail, '')
  const where = () =>
    `${game.id} turn ${table.turn.number} ${table.turn.step} ${table.asked?.kind ?? 'waiting'} after ${doing}`
  const note = (kind, text) => {
    appendFileSync(trail, `${kind}: ${text} (${where()})\n`)
    return findings.add(kind, text, where())
  }
  await listen(page, note, { database: false })
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => table.say(JSON.parse(String(payload))))
    socket.on('framereceived', ({ payload }) => table.hear(readFrame(payload)))
  })
  await page.goto(await start(servers, made))
  const person = new Hurried(page, table, touch, next, calm)
  person.pages = 1
  const see = async () => {
    let fresh = false
    const first = table.heardAt
    const page1 = await page.evaluate(shown)
    let wrong = differs(page1, table, table.asked)
    if (wrong.length > 0) {
      // What the page says late is no fault while it is on its way: it has a second and a half of quiet.
      await page.waitForTimeout(1500)
      wrong = table.heardAt === first ? differs(await page.evaluate(shown), table, table.asked) : []
    }
    for (const one of wrong) fresh = note('state', one) || fresh
    const fits = !(await page.evaluate(() => document.querySelector('#over-title') !== null))
    if (next() < looks) for (const one of await look(page, { fits })) fresh = note('look', one) || fresh
    for (const { kind, text } of await noticed(page)) fresh = note(kind, text) || fresh
    if (fresh) await findings.picture(page)
  }
  let stuck = 0
  let answers = 0
  let waits = 0
  while (Date.now() < until && !table.ended) {
    const question = table.asked
    if (question === null || (await person.current().catch(() => null)) !== String(question.id)) {
      waits += 1
      // The page shows the turns of the others at its pace, the messages come at once.
      if (waits === 200) {
        await see()
        if (question !== null && !table.ended) note('stuck', `the page never showed ${question.kind}`)
      }
      if (waits > 400) {
        note('stuck', 'nothing came for a minute')
        break
      }
      await page.waitForTimeout(100)
      continue
    }
    waits = 0
    await see()
    if (!calm && next() < (deeds === undefined ? 0.16 : 0.5)) {
      const names = deeds ?? Object.keys(DEEDS)
      doing = names[Math.floor(next() * names.length)]
      const after = await DEEDS[doing]({ page, person, next, size, table }).catch((error) => {
        appendFileSync(trail, `deed ${doing}: ${error.message.split('\n')[0]}\n`)
      })
      await see()
      if (after === 'close') {
        await page.keyboard.press('Escape')
        await page.waitForTimeout(300)
        doing = `closing: ${doing}`
        const left = await page.evaluate(() =>
          [...document.querySelectorAll('[role="dialog"],[role="menu"],[data-slot="popover-content"]')]
            .filter((one) => one.checkVisibility() && one.closest('[data-closed]') === null)
            .map((one) => one.getAttribute('data-slot') ?? one.getAttribute('aria-label') ?? one.tagName),
        )
        if (left.length > 0) appendFileSync(trail, `stays open after Escape: ${left.join(', ')}\n`)
        for (let tries = 0; tries < 2 && left.length > 0; tries += 1) await page.keyboard.press('Escape')
      }
      if (doing === 'turn' || doing.startsWith('zoom')) {
        const said = await person.answer(table.asked ?? question).catch(() => 'failed')
        doing = `${doing}, ${said}`
        await see()
        await DEEDS['turn back']({ page, size })
      }
      continue
    }
    const said = await person.answer(question).catch((error) => `failed: ${error.message.split('\n')[0]}`)
    answers += 1
    doing = `${question.kind}: ${said}`
    appendFileSync(trail, `${table.turn.number} ${table.turn.step} ${doing}\n`)
    if (said === 'stuck' || said.startsWith('failed')) {
      stuck += 1
      if (table.asked?.id === question.id) note('stuck', `${question.kind} ${said}`)
      await findings.picture(page)
      if (stuck > 12) break
    }
  }
  if (table.ended) {
    doing = 'the end'
    await page
      .waitForSelector('#over-title', { timeout: 6000 })
      .catch(() => note('stuck', 'the game is over and the page does not say so'))
    await page.waitForTimeout(800)
    for (const one of await look(page, { fits: false })) note('look', one)
    await findings.picture(page)
  }
  const end = {
    id: game.id,
    answers,
    stuck,
    turn: table.turn.number,
    ended: table.ended,
    address: page.url(),
  }
  await context.close()
  return end
}
