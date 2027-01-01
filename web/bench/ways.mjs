/**
 * Plays the ways beside the plain table whole, with every person in a browser of their own: docs/ui-measure.md, The
 * other ways to play. Each way goes from the create form to what comes after the game.
 *
 *   node web/bench/ways.mjs --at <web with a database and precons> --out <dir>
 *     [--ways delve,giant,six,duel] [--sizes 1400x900,1280x720,390x844,844x390] [--minutes 15] [--together 3]
 *
 * The server needs cards and precons (`mtg-cli ingest`) and `MTG_TEST_HOOKS=1`, with which a boss that still stands after
 * the minutes concedes, so that the rewards come. In the duel a third person watches and changes sides, and its film is
 * opened afterwards.
 */
import { chromium } from '@playwright/test'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { BROWSER } from './evening/replayed.mjs'
import { Seated } from './evening/seated.mjs'
import { watch } from './evening/watch.mjs'

const { values: options } = parseArgs({
  options: {
    at: { type: 'string' },
    out: { type: 'string' },
    ways: { type: 'string', default: 'delve,giant,six,duel' },
    sizes: { type: 'string', default: '1400x900,1280x720,390x844,844x390' },
    minutes: { type: 'string', default: '15' },
    together: { type: 'string', default: '3' },
  },
})
if (options.at === undefined || options.out === undefined)
  throw new Error('usage: node web/bench/ways.mjs --at <web> --out <dir>')
const PASSWORD = 'correct horse battery'
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)
const browser = await chromium.launch(BROWSER)

/** The people of one way at one size, and the pictures of every page they pass. */
class Party {
  constructor(way, size) {
    this.name = `${way}-${size}`
    this.place = path.resolve(options.out, this.name)
    mkdirSync(path.join(this.place, 'pages'), { recursive: true })
    const [width, height] = size.split('x').map(Number)
    this.viewport = { width, height }
    this.touch = Math.min(width, height) < 400
    this.people = []
    this.steps = []
    this.until = Date.now() + Number(options.minutes) * 60_000
  }

  async join(who) {
    const context = await browser.newContext({
      baseURL: options.at,
      viewport: this.viewport,
      hasTouch: this.touch,
      isMobile: this.touch,
      colorScheme: 'dark',
      serviceWorkers: 'block',
    })
    await context.addInitScript(watch)
    const name = `${who}_${Math.random().toString(36).slice(2, 7)}`
    const made = await context.request.post('/api/auth/register', {
      headers: { origin: options.at },
      data: { username: name, password: PASSWORD },
    })
    if (!made.ok()) throw new Error(`no account: ${made.status()}`)
    const page = await context.newPage()
    page.setDefaultTimeout(20_000)
    const person = { who, name, context, page }
    this.people.push(person)
    return person
  }

  /** Does one thing and looks at every page after it; a thing that cannot be done is told and ends the way. */
  async step(what, act) {
    const from = Date.now()
    const wrong = await act().then(
      () => null,
      (error) => error.message.split('\n')[0],
    )
    await this.people[0]?.page.waitForTimeout(700)
    const at = String(this.steps.length + 1).padStart(2, '0')
    for (const { who, page } of this.people)
      await page
        .screenshot({
          path: path.join(this.place, 'pages', `${at}-${what.replaceAll(/\W+/g, '-')}-${who}.jpg`),
          type: 'jpeg',
          quality: 75,
        })
        .catch(() => undefined)
    this.steps.push({ what, ms: Date.now() - from, ...(wrong === null ? {} : { wrong }) })
    writeFileSync(path.join(this.place, 'steps.json'), JSON.stringify(this.steps, null, 1))
    if (wrong !== null) throw new Error(`${this.name} at ${what}: ${wrong}`)
  }

  /** Follows `people` into a game at the seats `at`, among `names`, before the game begins. */
  sit(people, { names, at, foes, shared }) {
    for (const [place, person] of people.entries()) {
      const me = at[place]
      person.seated = new Seated(
        person.page,
        { names, me, foes: foes(me), shared },
        this.touch,
        path.join(this.place, person.who),
      )
    }
  }

  async play(people) {
    await Promise.all(people.map(({ seated }) => seated.play(this.until)))
    for (const { who, seated } of people)
      say(
        `${this.name} ${who}: ${seated.ended ? 'over' : 'stopped'} on turn ${seated.seen.turn.number}, ${seated.stuck} times stuck`,
      )
  }

  async close() {
    for (const { context } of this.people) await context.close()
  }
}

const press = (page, name, role = 'button') =>
  page
    .getByRole(role, { name, exact: typeof name === 'string' })
    .first()
    .click()

async function precons(context) {
  const { precons: all } = await (await context.request.get('/api/precons', { timeout: 120_000 })).json()
  return all.filter((one) => one.playable && one.commanders.length > 0)
}

/** Takes the deck at `place` of the lists that come with the game. */
async function chooseBuiltIn(page, place) {
  await press(page, 'Built-in', 'tab')
  await page.locator('[data-deck-option]').nth(place).click()
  await page.locator('[data-slot="deck-note"]').filter({ hasText: 'Your deck is now' }).waitFor()
}

/** Takes a deck in the lobby's list. */
async function choose(page, deck) {
  await press(page, 'Precons', 'tab')
  await page.getByRole('searchbox', { name: 'Search precons' }).fill(deck.name)
  await page.locator(`[data-deck-option="precon:${deck.code}"]`).click()
  await page.locator('[data-slot="deck-note"]').filter({ hasText: 'Your deck is now' }).waitFor()
}

/** A game made with the form for `seats`, the last `bots` of them bots; `guests` come by its link. */
async function gathered(party, { format, mode, seats, bots }, host, guests) {
  await party.step('the form', () => host.page.goto('/new'))
  await party.step('what is played', async () => {
    await host.page.getByRole('radio', { name: format }).check()
    if (mode !== undefined) await host.page.getByRole('radio', { name: mode }).check()
    // A mode that fixes its number of seats leaves nothing to fill in.
    const places = host.page.getByLabel('Seats', { exact: true })
    if (await places.isEditable()) await places.fill(String(seats))
    await host.page.locator('#bot-count').selectOption(String(bots))
  })
  await party.step('the lobby', async () => {
    await press(host.page, 'Create game')
    await host.page.waitForURL(/\/game\//)
  })
  const id = new URL(host.page.url()).pathname.split('/').at(-1)
  const info = await (await host.context.request.get(`/api/games/${id}/invites`)).json()
  await party.step('a friend opens the link', async () => {
    for (const { page } of guests) await page.goto(`/join/${info.code ?? info.join_code}`)
  })
  await party.step('the friend sits down', async () => {
    for (const { page } of guests) {
      await press(page, /^(Join|Take a seat|Play)/)
      await page.waitForURL(/\/game\//)
    }
  })
  return id
}

/** Two-Headed Giant, a free-for-all of six and a duel: two people and the bots that are left. */
async function table(way, size, setting) {
  const party = new Party(way, size)
  try {
    const ada = await party.join('ada')
    const bea = await party.join('bea')
    const people = [ada, bea]
    // The bots sit after the host, the friend on the seat they leave.
    const bots = Array.from({ length: setting.bots }, (_, place) => `Bot ${place + 1}`)
    const names = [ada.name, ...bots, bea.name]
    party.sit(people, { names, at: [0, setting.seats - 1], ...setting.sides })
    const id = await gathered(party, setting, ada, [bea])
    const decks = setting.decks ? (await precons(ada.context)).slice(0, 2) : []
    await party.step('the decks', async () => {
      for (const [at, { page }] of people.entries())
        await (setting.decks ? choose(page, decks[at]) : chooseBuiltIn(page, at))
    })
    await party.step('ready', async () => {
      for (const { page } of people) await press(page, 'Ready')
      for (const { page } of people) await page.locator('[data-region="bar"]').waitFor({ timeout: 60_000 })
    })
    let eve = null
    if (setting.watched) {
      eve = await party.join('eve')
      await party.step('a stranger watches', async () => {
        await eve.page.goto(`/watch/${id}`)
        await eve.page.locator('[data-slot="watching"]').first().waitFor()
      })
    }
    const playing = party.play(people)
    if (eve !== null) {
      let side = 0
      const turns = setInterval(() => {
        side = (side + 1) % 3
        const shot = path.join(party.place, 'pages', `watch-${Date.now()}-side-${side}.jpg`)
        eve.page.keyboard
          .press(String(side))
          .then(() => eve.page.waitForTimeout(600))
          .then(() => eve.page.screenshot({ path: shot, type: 'jpeg', quality: 75 }))
          .catch(() => undefined)
      }, 8000)
      await playing
      clearInterval(turns)
    } else await playing
    await party.step('after the last turn', async () => undefined)
    // Who is out already has nothing to concede.
    if (!ada.seated.ended && (await bea.page.getByText('You are out of the game').count()) === 0)
      await party.step('a concession', async () => {
        await press(bea.page, 'Table menu')
        await press(bea.page, 'Concede')
        await press(bea.page.getByRole('alertdialog'), 'Concede')
      })
    if (setting.watched) {
      await party.step('the film', async () => {
        await ada.page.goto(`/replay/${id}`)
        await ada.page.getByLabel('Replay', { exact: true }).waitFor()
      })
      await party.step('the film goes on', async () => {
        for (let times = 0; times < 12; times += 1) await ada.page.keyboard.press('ArrowRight')
      })
      await party.step('the film plays', () => press(ada.page, /^Play\b/))
      await party.step('the last step of the film', () => ada.page.keyboard.press('End'))
      await party.step('the film from the other side', () =>
        ada.page.getByLabel('Seen from').selectOption('1'),
      )
    }
  } finally {
    await party.close()
  }
}

/** A Delves run of two heroes: the party, the first boss, the rewards and the camp after them. */
async function delve(size) {
  const party = new Party('delve', size)
  try {
    const ada = await party.join('ada')
    const bea = await party.join('bea')
    const people = [ada, bea]
    party.sit(people, { names: [ada.name, bea.name, 'Boss'], at: [0, 1], foes: () => [2], shared: true })
    await party.step('the page of runs', () => ada.page.goto('/delves'))
    await party.step('a new run', async () => {
      await ada.page.getByLabel('Seed code (optional)').fill('WAYS')
      await press(ada.page, 'Create delve')
      await ada.page.waitForURL(/\/delves\/[0-9a-f-]{36}$/)
    })
    const run = new URL(ada.page.url()).pathname.split('/').at(-1)
    const { code } = await (await ada.context.request.get(`/api/delves/${run}`)).json()
    await party.step('a friend opens the link', () => bea.page.goto(`/delves/join/${code}`))
    await party.step('the friend joins', async () => {
      await press(bea.page, /^Join/)
      await bea.page.waitForURL(/\/delves\/[0-9a-f-]{36}$/)
    })
    const decks = (await precons(ada.context)).slice(0, 2)
    for (const [at, { page, name }] of people.entries()) {
      await party.step(`the decks of hero ${at + 1}`, () =>
        page.getByRole('button', { name: `Choose a deck for ${name}` }).click(),
      )
      await party.step(`the deck of hero ${at + 1}`, async () => {
        const dialog = page.getByRole('dialog')
        await dialog.getByLabel('Search decks').fill(decks[at].name)
        await dialog.locator(`[data-deck="precon:${decks[at].code}"]`).click()
        await dialog.getByRole('button', { name: /^Take / }).click()
      })
    }
    await party.step('descend', () => press(ada.page, 'Descend'))
    await party.step('the boss', async () => {
      for (const { page } of people) await press(page, 'Enter the fight', 'link')
    })
    await party.step('ready to fight', async () => {
      for (const { page } of people) await press(page, 'Ready to fight')
      for (const { page } of people) await page.locator('[data-region="bar"]').waitFor({ timeout: 60_000 })
    })
    await party.play(people)
    // Who is out already has nothing to concede.
    if (!ada.seated.ended && (await bea.page.getByText('You are out of the game').count()) === 0)
      await party.step('the boss gives up', async () => {
        const headers = { origin: options.at }
        await ada.context.request.post(`/api/test/delves/${run}/boss-concedes`, { headers })
        await ada.page.locator('[data-slot="fight-result"]').waitFor()
      })
    await party.step('the fight is over', async () => undefined)
    await party.step('back to the run', async () => {
      for (const { page } of people) {
        const on = page.locator('[data-slot="fight-continue"]').first()
        if (await on.isVisible()) await on.click()
        await page.waitForURL(/\/delves\//)
      }
    })
    // What a hero may take, then the camp the party goes to and what it holds: each picks the first thing offered.
    for (let round = 1; round <= 8; round += 1)
      await party.step(`reward ${round}`, async () => {
        for (const { page } of people) {
          const first = page
            .locator('main')
            .getByRole('button', { name: /^(Take (?!none)|Vote for|Rest|Buy|Skip|Leave|Done)/ })
            .and(page.locator(':not([disabled], [aria-disabled="true"])'))
            .first()
          if (await first.isVisible()) await first.click()
          await page.waitForTimeout(500)
        }
      })
  } finally {
    await party.close()
  }
}

const teams = { foes: (me) => (me === 0 || me === 3 ? [1, 2] : [0, 3]), shared: true }
const each = (seats) => ({
  foes: (me) => Array.from({ length: seats }, (_, seat) => seat).filter((seat) => seat !== me),
  shared: false,
})
const WAYS = {
  delve,
  giant: (size) =>
    table('giant', size, {
      format: /^Commander/,
      mode: /^Two-Headed Giant/,
      seats: 4,
      bots: 2,
      decks: true,
      sides: teams,
    }),
  six: (size) => table('six', size, { format: /^Commander/, seats: 6, bots: 4, decks: true, sides: each(6) }),
  duel: (size) =>
    table('duel', size, {
      format: /^Normal/,
      seats: 2,
      bots: 0,
      decks: false,
      sides: each(2),
      watched: true,
    }),
}

const queue = options.sizes
  .split(',')
  .flatMap((size) => options.ways.split(',').map((way) => () => WAYS[way](size)))
try {
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let next = queue.shift(); next !== undefined; next = queue.shift())
        await next().catch((error) => say(error.message))
    }),
  )
} finally {
  await browser.close()
}
