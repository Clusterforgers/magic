/**
 * Plays whole evenings of friends, each person in a browser of their own at a size of their own: docs/ui-measure.md, An
 * evening among friends. From the create form over the link, the decks and the new hands to the talk, a take-back, a lost
 * connection inside an own question, a player who gives up and watches on, the end, the numbers, the film and the next
 * game with other decks.
 *
 *   node web/bench/friends.mjs --at <web with a database and precons> --out <dir>
 *     [--evenings four-dark,bots-light] [--minutes 2] [--life 12] [--together 2]
 *
 * Every page is looked at after every answer and every deed; `found.tsv` holds the kinds of findings, `<evening>/` a
 * picture of every page after every deed and `steps.json` what could not be done.
 */
import { chromium } from '@playwright/test'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { BROWSER } from './evening/replayed.mjs'
import { Findings, Fold, Hurried, random } from './faults/games.mjs'
import { listen, look, noticed } from './faults/look.mjs'
import { differs, shown } from './faults/state.mjs'
import { readFrame } from './lib/frame.mjs'

const { values: options } = parseArgs({
  options: {
    at: { type: 'string' },
    out: { type: 'string' },
    evenings: { type: 'string', default: '' },
    minutes: { type: 'string', default: '2' },
    life: { type: 'string', default: '12' },
    together: { type: 'string', default: '2' },
  },
})
if (options.at === undefined || options.out === undefined)
  throw new Error('usage: node web/bench/friends.mjs --at <web> --out <dir>')
const PASSWORD = 'correct horse battery'
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)
const SIZES = {
  desk: { width: 1400, height: 900 },
  phone: { width: 390, height: 844 },
  side: { width: 844, height: 390 },
}
const QUIET_MS = 1500

const each = (seats) => (me) => Array.from({ length: seats }, (_, seat) => seat).filter((seat) => seat !== me)
const commander = { format: /^Commander/, seats: 4, bots: 0, precons: true, foes: each(4), shared: false }
/** What is played, and by whom: the host first, `late` the one who comes when the others are ready. */
const TABLES = {
  four: { ...commander, people: { ada: 'desk', bo: 'phone', cy: 'side', di: 'desk' }, late: 'di' },
  bots: { ...commander, bots: 2, people: { ada: 'desk', bo: 'phone' }, late: 'bo', watcher: 'phone' },
  duel: {
    format: /^Normal/,
    seats: 2,
    bots: 0,
    precons: false,
    foes: each(2),
    shared: false,
    people: { ada: 'phone', bo: 'side' },
    late: 'bo',
    watcher: 'desk',
  },
  giant: {
    ...commander,
    mode: /^Two-Headed Giant/,
    people: { ada: 'desk', bo: 'phone', cy: 'side', di: 'phone' },
    late: 'cy',
    // The teams sit side by side by turns: see the lobby's own columns.
    foes: null,
    shared: true,
  },
  boss: {
    delve: true,
    precons: true,
    people: { ada: 'desk', bo: 'phone' },
    late: 'bo',
    foes: () => [2],
    shared: true,
  },
}

const browser = await chromium.launch(BROWSER)
const findings = new Findings(path.resolve(options.out))

const press = (page, name, role = 'button') =>
  page
    .getByRole(role, { name, exact: typeof name === 'string' })
    .filter({ visible: true })
    .first()
    .click({ timeout: 6000 })

/** One person: their browser, what the server told them and the plain player who answers for them. */
class Friend {
  constructor(evening, who, size) {
    Object.assign(this, { evening, who, size, doing: 'opened', out: false, answers: 0, stuck: 0 })
    this.viewport = SIZES[size]
    this.touch = size !== 'desk'
    this.name = `${{ ada: 'Ada', bo: 'Bo', cy: 'Cyprian', di: 'Dietlinde', eve: 'Eve' }[who]}_${Math.random().toString(36).slice(2, 6)}`
  }

  async arrive() {
    this.context = await browser.newContext({
      baseURL: options.at,
      viewport: this.viewport,
      hasTouch: this.touch,
      isMobile: this.touch,
      colorScheme: this.evening.theme,
      serviceWorkers: 'block',
    })
    await this.context.addInitScript(() => {
      const Socket = window.WebSocket
      window.__sockets = []
      window.WebSocket = class extends Socket {
        constructor(...given) {
          super(...given)
          window.__sockets.push(this)
        }
      }
    })
    const made = await this.context.request.post('/api/auth/register', {
      headers: { origin: options.at },
      data: { username: this.name, password: PASSWORD },
    })
    if (!made.ok()) throw new Error(`no account: ${made.status()}`)
    this.page = await this.context.newPage()
    this.page.setDefaultTimeout(10_000)
    // What a page without its network cannot load is the deed's doing.
    await listen(this.page, (kind, text) => {
      if (!this.offline) findings.add(kind, text, this.where())
    })
    this.follow([])
    this.page.on('websocket', (socket) => {
      socket.on('framesent', ({ payload }) => this.table.say(JSON.parse(String(payload))))
      socket.on('framereceived', ({ payload }) => this.table.hear(readFrame(payload)))
    })
  }

  /** Begins to follow a new game. */
  follow(names, me = 0, foes = [], shared = false) {
    this.table = Object.assign(new Fold(names), { me, foes, shared })
    this.out = false
    this.person = new Hurried(this.page, this.table, this.touch, this.evening.next, true)
  }

  where() {
    const { turn, asked } = this.table
    return `${this.evening.name} ${this.who} ${this.size} turn ${turn.number} ${turn.step} ${asked?.kind ?? 'waiting'} after ${this.doing}`
  }

  /** Looks at the page for everything a script can tell is wrong; `state` holds the table to the server's words too. */
  async see(state = true) {
    const { page, table } = this
    if (this.offline) return
    let fresh = false
    const note = (kind, text) => {
      fresh = findings.add(kind, text, this.where()) || fresh
    }
    const fits = await page.evaluate(
      () =>
        document.querySelector('[data-region="bar"]') !== null &&
        document.querySelector('#over-title') === null,
    )
    if (fits && state && table.players !== undefined) {
      const first = table.heardAt
      let wrong = differs(await page.evaluate(shown), table, table.asked, table.viewer)
      if (wrong.length > 0) {
        await page.waitForTimeout(QUIET_MS)
        wrong =
          table.heardAt === first ? differs(await page.evaluate(shown), table, table.asked, table.viewer) : []
      }
      for (const one of wrong) note('state', one)
    }
    for (const one of await look(page, { fits })) note('look', one)
    for (const { kind, text } of await noticed(page)) note(kind, text)
    if (fresh) await findings.picture(page)
  }

  /** Answers one question if there is one; false where there was nothing to answer. */
  async turn() {
    const question = this.table.asked
    if (question === null || (await this.person.current().catch(() => null)) !== String(question.id))
      return false
    await this.see()
    const said = await this.person
      .answer(question)
      .catch((error) => `failed: ${error.message.split('\n')[0]}`)
    this.answers += 1
    this.doing = `${question.kind}: ${said}`
    if ((said === 'stuck' || said.startsWith('failed')) && this.table.asked?.id === question.id) {
      this.stuck += 1
      findings.add('stuck', `${question.kind} ${said}`, this.where())
      await findings.picture(this.page)
    }
    return true
  }
}

/** What a friend does between two answers, by name, with how many answers into the game it comes. */
const DEEDS = [
  {
    at: 3,
    who: 'bo',
    what: 'says hello',
    async act({ page }) {
      await openChat(page)
      const field = page.getByRole('textbox', { name: /message|chat/i }).first()
      await field.fill('Good luck, all of you! Who takes the first turn?')
      await field.press('Enter')
      await page.waitForTimeout(400)
      await closeSide(page)
    },
  },
  { at: 4, who: 'ada', what: 'sees the hello', act: async () => undefined },
  {
    at: 6,
    who: 'ada',
    what: 'opens the reactions',
    act: ({ page }) =>
      page
        .getByRole('button', { name: /^React/ })
        .filter({ visible: true })
        .first()
        .click({ timeout: 2000 }),
  },
  {
    at: 6,
    who: 'ada',
    what: 'reacts',
    async act({ page }) {
      await page.locator('[data-slot="popover-content"] button:visible').first().click({ timeout: 2000 })
      await page.keyboard.press('Escape')
    },
  },
  { at: 9, who: 'ada', what: 'goes back a step', act: (friend) => back(friend) },
  { at: 10, who: 'bo', what: 'goes back a step', act: (friend) => back(friend) },
  {
    at: 12,
    who: 'bo',
    what: 'loses the connection',
    own: true,
    async act(friend) {
      const { page, context, table } = friend
      friend.before = {
        id: table.asked?.id,
        text: await page.locator('[data-slot="prompt-text"]:visible').first().textContent({ timeout: 1000 }),
      }
      friend.offline = true
      await context.setOffline(true)
      await page.evaluate(() => window.__sockets.at(-1)?.close())
      await page.waitForTimeout(2500)
    },
  },
  {
    at: 12,
    who: 'bo',
    what: 'comes back',
    async act(friend) {
      const { page, context, table } = friend
      await context.setOffline(false)
      await page.evaluate(() => window.dispatchEvent(new Event('online')))
      await page.waitForFunction(
        (id) => document.querySelector(`[data-decision-id="${id}"]`) !== null,
        friend.before.id,
        { timeout: 12_000 },
      )
      friend.offline = false
      await page.waitForTimeout(300)
      const text = await page
        .locator('[data-slot="prompt-text"]:visible')
        .first()
        .textContent({ timeout: 1000 })
      if (text !== friend.before.text)
        throw new Error(`asked "${friend.before.text}" before and "${text}" after`)
      if (table.asked?.id !== friend.before.id) throw new Error('another question after coming back')
    },
  },
  {
    at: 14,
    who: 'ada',
    what: 'loads the page again',
    own: true,
    async act({ page }) {
      await page.reload()
      await page.waitForSelector('[data-slot="table-grid"]', { timeout: 15_000 })
    },
  },
]

async function openChat(page) {
  const sheet = page.getByRole('button', { name: /^Commands, log/ })
  if (await sheet.isVisible()) await sheet.click()
  await page.getByRole('tab', { name: /^Chat/ }).click({ timeout: 3000 })
}

async function closeSide(page) {
  const close = page.getByRole('button', { name: /^Close (the )?(panel|side|sheet|log|chat)/i })
  if (await close.first().isVisible()) await close.first().click()
  else await page.keyboard.press('Escape')
}

async function back({ page }) {
  const button = page
    .getByRole('button', { name: /^(Back to |Take back|Undo)/ })
    .and(page.locator(':not([aria-disabled="true"], [disabled])'))
    .filter({ visible: true })
    .first()
  await button.click({ timeout: 1500 })
}

/** The people of one evening and the pictures of what they saw. */
class Evening {
  constructor(name) {
    const [kind, theme] = name.split('-')
    Object.assign(this, { name, kind, theme, setting: TABLES[kind], steps: [], friends: [] })
    this.place = path.resolve(options.out, name)
    this.next = random([...name].reduce((sum, sign) => sum + sign.charCodeAt(0), 7))
    mkdirSync(this.place, { recursive: true })
  }

  async arrive(who, size) {
    const friend = new Friend(this, who, size)
    await friend.arrive()
    this.friends.push(friend)
    return friend
  }

  /** Does one thing, then takes a picture of every page and looks at it. */
  async step(what, act, { must = false, state = false } = {}) {
    const from = Date.now()
    const wrong = await act().then(
      () => null,
      (error) => error.message.split('\n')[0].slice(0, 300),
    )
    const ms = Date.now() - from
    await this.friends[0].page.waitForTimeout(500)
    const at = String(this.steps.length + 1).padStart(2, '0')
    await Promise.all(
      this.friends.map(async (friend) => {
        friend.doing = what
        await friend.page
          .screenshot({
            path: path.join(this.place, `${at}-${what.replaceAll(/\W+/g, '-')}-${friend.who}.jpg`),
            type: 'jpeg',
            quality: 80,
          })
          .catch(() => undefined)
        await friend
          .see(state)
          .catch((error) => findings.add('look failed', error.message.split('\n')[0], friend.where()))
      }),
    )
    this.steps.push({ what, ms, ...(wrong === null ? {} : { wrong }) })
    writeFileSync(path.join(this.place, 'steps.json'), JSON.stringify(this.steps, null, 1))
    if (wrong !== null) {
      say(`${this.name}: ${what}: ${wrong}`)
      if (must) throw new Error(`${what}: ${wrong}`)
    }
  }

  async evening() {
    const { setting } = this
    const people = Object.entries(setting.people)
    const early = people.filter(([who]) => who !== setting.late)
    for (const [who, size] of early) await this.arrive(who, size)
    const [host] = this.friends
    if (setting.delve) await this.delve(host)
    else await this.game(host)
    await this.play()
    await this.after(host)
  }

  async game(host) {
    const { setting } = this
    await this.step('the form', () => host.page.goto('/new'), { must: true })
    await this.step(
      'what is played',
      async () => {
        const { page } = host
        await page.getByRole('radio', { name: setting.format }).check()
        if (setting.mode !== undefined) await page.getByRole('radio', { name: setting.mode }).check()
        const places = page.getByLabel('Seats', { exact: true })
        if (await places.isEditable()) await places.fill(String(setting.seats))
        await page.locator('#bot-count').selectOption(String(setting.bots))
        await page.getByRole('switch', { name: 'Free new opening hands' }).click()
        await page
          .locator('summary, button')
          .filter({ hasText: /^House rules/, visible: true })
          .first()
          .click()
        await page.getByLabel('Starting life', { exact: true }).fill(options.life)
      },
      { must: true },
    )
    await this.step(
      'the lobby',
      async () => {
        await press(host.page, 'Create game')
        await host.page.waitForURL(/\/game\//)
      },
      { must: true },
    )
    this.id = new URL(host.page.url()).pathname.split('/').at(-1)
    const info = await (await host.context.request.get(`/api/games/${this.id}/invites`)).json()
    const code = info.code ?? info.join_code
    const sit = async (friends) => {
      for (const { page } of friends) await page.goto(`/join/${code}`)
      await this.friends[0].page.waitForTimeout(400)
      for (const { page } of friends) {
        await press(page, /^(Join|Take a seat|Play)/)
        await page.waitForURL(/\/game\//)
      }
    }
    const guests = this.friends.slice(1)
    if (guests.length > 0) await this.step('friends sit down', () => sit(guests), { must: true })
    await this.step('decks and ready', () => this.decksAndReady(this.friends, 0), { must: true })
    const late = await this.arrive(setting.late, setting.people[setting.late])
    await this.step('the late one opens the link', () => late.page.goto(`/join/${code}`), { must: true })
    await this.step('the late one sits down', () => sit([late]), { must: true })
    await this.step(
      'the late one is ready',
      async () => {
        await this.decksAndReady([late], 4)
        for (const { page } of this.friends)
          await page.locator('[data-region="bar"]').waitFor({ timeout: 40_000 })
      },
      { must: true },
    )
  }

  /** Each takes the deck `from` on from the lists and presses Ready. */
  async decksAndReady(friends, from) {
    for (const [at, { page }] of friends.entries()) {
      await press(page, this.setting.precons ? 'Precons' : 'Built-in', 'tab')
      const decks = page.locator('[data-deck-option]')
      await decks.first().waitFor()
      await decks.nth((from + at) % (await decks.count())).click()
      await page.locator('[data-slot="deck-note"]').filter({ hasText: 'Your deck is now' }).waitFor()
      await press(page, 'Ready')
    }
  }

  async delve(host) {
    await this.step('the page of runs', () => host.page.goto('/delves'), { must: true })
    await this.step(
      'a new run',
      async () => {
        await press(host.page, 'Create delve')
        await host.page.waitForURL(/\/delves\/[0-9a-f-]{36}$/)
      },
      { must: true },
    )
    const run = new URL(host.page.url()).pathname.split('/').at(-1)
    this.run = run
    const { code } = await (await host.context.request.get(`/api/delves/${run}`)).json()
    const late = await this.arrive(this.setting.late, this.setting.people[this.setting.late])
    await this.step('the late one opens the link', () => late.page.goto(`/delves/join/${code}`), {
      must: true,
    })
    await this.step(
      'the late one joins',
      async () => {
        await press(late.page, /^Join/)
        await late.page.waitForURL(/\/delves\/[0-9a-f-]{36}$/)
      },
      { must: true },
    )
    await this.step(
      'the decks of the heroes',
      async () => {
        for (const [at, { page, name }] of this.friends.entries()) {
          await page.getByRole('button', { name: `Choose a deck for ${name}` }).click()
          const dialog = page.getByRole('dialog')
          await dialog
            .locator('[data-deck^="precon:"]')
            .nth(at * 3)
            .click()
          await dialog.getByRole('button', { name: /^Take / }).click()
        }
      },
      { must: true },
    )
    await this.step(
      'descend',
      async () => {
        await press(host.page, 'Descend')
        // An unoptimised server takes its time to draw the map and the boss.
        for (const { page } of this.friends)
          await page.getByRole('link', { name: 'Enter the fight' }).waitFor({ timeout: 40_000 })
      },
      { must: true },
    )
    await this.step(
      'the fight',
      async () => {
        for (const { page } of this.friends) await press(page, 'Enter the fight', 'link')
      },
      { must: true },
    )
    await this.step(
      'ready to fight',
      async () => {
        for (const { page } of this.friends) await press(page, 'Ready to fight')
        for (const { page } of this.friends)
          await page.locator('[data-region="bar"]').waitFor({ timeout: 40_000 })
      },
      { must: true },
    )
    this.id = new URL(host.page.url()).pathname.split('/').at(-1)
  }

  /** The seats as the lobby gave them: everybody's own pod says which is theirs. */
  async seats() {
    const info = await (await this.friends[0].context.request.get(`/api/games/${this.id}`)).json()
    const names = info.seats.map(({ name }) => name)
    const teams = info.teams ?? info.seats.map(({ team }) => team)
    for (const friend of this.friends) {
      const me = names.indexOf(friend.name)
      if (me < 0) continue
      const all = names.map((_, seat) => seat)
      const foes =
        this.setting.foes?.(me) ?? all.filter((seat) => (teams[seat] ?? seat % 2) !== (teams[me] ?? me % 2))
      Object.assign(friend.table, { names, me, foes, shared: this.setting.shared })
    }
  }

  async play() {
    await this.seats()
    const players = [...this.friends]
    await this.step('a new hand for free', () => {
      // The team that does not begin is asked later (CR 805.3a).
      const asked = players.slice(1).find(({ table }) => table.asked?.kind === 'Mulligan') ?? players[0]
      return press(asked.page, 'Mulligan')
    })
    if (this.setting.watcher !== undefined) {
      const eve = await this.arrive('eve', this.setting.watcher)
      await this.step('a stranger watches', async () => {
        await eve.page.goto(`/watch/${this.id}`)
        await eve.page.locator('[data-slot="watching"]').first().waitFor()
      })
      await this.step('the stranger changes sides', () => eve.page.keyboard.press('2'))
    }
    const until = Date.now() + Number(options.minutes) * 60_000
    const deeds = DEEDS.map((deed) => ({ ...deed, done: false }))
    let quits = players.length > 2 ? players.at(-1) : null
    while (Date.now() < until && players.some(({ table }) => !table.ended)) {
      let moved = false
      for (const friend of players) {
        if (friend.out || friend.table.ended) continue
        for (const deed of deeds) {
          if (deed.done || deed.who !== friend.who || friend.answers < deed.at) continue
          const kind = friend.table.asked?.kind
          if (deed.own && (kind === undefined || (kind === 'Priority' && friend.answers < deed.at + 8))) break
          deed.done = true
          await this.step(`${friend.who} ${deed.what}`, () => deed.act(friend), { state: true })
        }
        if (friend === quits && friend.answers >= 14) {
          quits = null
          await this.concede(friend)
          await this.step(
            `${friend.who} watches on beside another`,
            async () => {
              await friend.page.waitForTimeout(600)
              await friend.page.keyboard.press('1')
            },
            { state: false },
          )
          continue
        }
        moved =
          (await friend.turn().catch((error) => {
            findings.add('failed', error.message.split('\n')[0], friend.where())
            return false
          })) || moved
      }
      if (!moved) await this.friends[0].page.waitForTimeout(100)
    }
    say(
      `${this.name}: ${players.map((one) => `${one.who} ${one.answers} answers ${one.stuck} stuck`).join(', ')}, turn ${players[0].table.turn.number}`,
    )
    await this.step('the table late in the game', async () => undefined, { state: true })
    if (this.setting.delve) return
    for (const friend of players.slice(1)) if (!friend.out && !friend.table.ended) await this.concede(friend)
    const [ada] = players
    if (!ada.table.ended && this.setting.bots > 0) await this.concede(ada)
  }

  async concede(friend) {
    await this.step(`${friend.who} gives up`, async () => {
      await press(friend.page, 'Table menu')
      await press(friend.page, 'Concede')
      await press(friend.page.getByRole('alertdialog'), 'Concede')
      friend.out = true
      friend.table.asked = null
    })
  }

  async after(host) {
    const second = this.friends[1]
    // Bots play on when the last person has given up.
    const ends = this.setting.bots > 0 ? 120_000 : 15_000
    await this.step('the end', async () => {
      if (this.setting.delve) {
        const headers = { origin: options.at }
        await host.context.request.post(`/api/test/delves/${this.run}/boss-concedes`, { headers })
        await host.page.locator('[data-slot="fight-result"]').first().waitFor()
        return
      }
      for (const { page } of this.friends) await page.locator('#over-title').waitFor({ timeout: ends })
    })
    await this.step('the awards have come', () => host.page.waitForTimeout(2500))
    if (this.setting.delve) {
      await this.step('back to the run', async () => {
        for (const { page } of this.friends) {
          const on = page.locator('[data-slot="fight-continue"]').filter({ visible: true }).first()
          if (await on.isVisible()) await on.click()
          await page.waitForURL(/\/delves\//)
        }
      })
      return
    }
    await this.step('the look back at the table', () => press(second.page, /^Look at the table/))
    await this.step('another deck, please', async () => {
      await press(host.page, 'Another deck')
      await host.page.getByRole('button', { name: 'Ready', exact: true }).waitFor()
      await host.page.waitForTimeout(3200)
    })
    await this.step('the others come again', async () => {
      for (const { page, who } of this.friends.slice(1)) if (who !== 'eve') await press(page, /^Play again/)
    })
    await this.step('the next game', async () => {
      await this.decksAndReady([host], 7)
      for (const { page, who } of this.friends)
        if (who !== 'eve') await page.getByRole('heading', { name: 'Opening hands' }).waitFor()
    })
    await this.step('the film', async () => {
      await host.page.goto(`/replay/${this.id}`)
      await second.page.goto(`/replay/${this.id}`)
      for (const { page } of [host, second]) await page.getByLabel('Replay', { exact: true }).waitFor()
    })
    await this.step('the film goes on', async () => {
      for (let times = 0; times < 14; times += 1) await host.page.keyboard.press('ArrowRight')
      await second.page.keyboard.press('End')
    })
    await this.step('the numbers', async () => {
      await host.page.goto('/stats')
      await second.page.goto('/games')
    })
    await this.step('the front page', async () => {
      for (const { page } of [host, second]) await page.goto('/')
    })
  }

  async close() {
    for (const { context } of this.friends) await context.close().catch(() => undefined)
  }
}

const ALL = [
  'four-light',
  'four-dark',
  'bots-light',
  'bots-dark',
  'duel-light',
  'duel-dark',
  'giant-light',
  'boss-light',
  'boss-dark',
]
const queue = options.evenings === '' ? ALL : options.evenings.split(',')
try {
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let name = queue.shift(); name !== undefined; name = queue.shift()) {
        const evening = new Evening(name)
        await evening.evening().catch((error) => say(`${name} ended early: ${error.message.split('\n')[0]}`))
        await evening.close()
      }
    }),
  )
  say(`${findings.write()} kinds of findings in ${findings.out}/found.tsv`)
} finally {
  await browser.close()
}
process.exitCode = findings.kinds.size === 0 ? 0 : 1
