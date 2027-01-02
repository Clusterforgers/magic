/** A signed-in player's account in memory: the bench server has no database, so a flow's page is answered from here. */

import { readFileSync } from 'node:fs'
import path from 'node:path'
import { gunzipSync } from 'node:zlib'

/** The answers of the stats pages: the wire fixture's circle of Ada and her friends. */
const STATS = JSON.parse(
  readFileSync(path.join(import.meta.dirname, '../../src/protocol/fixtures/stats.json'), 'utf8'),
)

/** The recorded game of `/dev/replay?game=long` as the server answers it: the replay and its head. */
const FILM = (() => {
  const file = path.join(import.meta.dirname, '../../src/features/replay/dev/films/long.txt')
  const { result, moments, steps } = JSON.parse(gunzipSync(Buffer.from(readFileSync(file, 'utf8'), 'base64')))
  const names = ['Ada', 'Bo', 'Cy', 'Dee']
  const turns = []
  const life = names.map(() => [])
  for (const [step, { table }] of steps.entries()) {
    const { number, active } = table.turn
    if (table.stage === 'Turns' && turns.at(-1)?.turn !== number)
      turns.push({ turn: number, seat: active, step })
    for (const [seat, player] of table.players.entries())
      if (life[seat].at(-1)?.life !== player.life) life[seat].push({ step, life: player.life })
  }
  const total = steps.length
  return {
    replay: { seat: 0, viewer: 0, names, result, total, first: 0, steps },
    head: { seat: 0, names, result, total, turns, life, moments, source: 'Recorded', cut_short: null },
  }
})()

/** A Delves run of three heroes at two of its stops, and what the page knows of its world. */
const DELVE = JSON.parse(readFileSync(path.join(import.meta.dirname, 'delve.json'), 'utf8'))

/** The run `view` after the first hero's answer: a vote stands on its room, and what was offered is gone. */
function delved(view, action) {
  const next = structuredClone(view)
  if (action.kind === 'vote') next.run.votes[0] = action.node
  else next.run.heroes[0].offers = []
  return next
}

const NOW = Date.now()
const ago = (days) => new Date(NOW - days * 86_400_000).toISOString().replace(/\.\d+/, '')
const id = (name) => `oracle-${name.toLowerCase().replace(/\W+/g, '-')}`

const KNOWN = {
  'Goblin Guide': ['{R}', 1, 'Creature — Goblin Scout'],
  'Lightning Bolt': ['{R}', 1, 'Instant'],
  'Lava Spike': ['{R}', 1, 'Sorcery — Arcane'],
  Skullcrack: ['{1}{R}', 2, 'Instant'],
  Mountain: ['', 0, 'Basic Land — Mountain'],
}
const hit = (name) => {
  const [mana_cost, mana_value, type_line] = KNOWN[name]
  const colors = name === 'Mountain' ? [] : ['R']
  return {
    oracle_id: id(name),
    name,
    mana_cost,
    mana_value,
    type_line,
    colors,
    color_identity: ['R'],
    images: { card: null, faces: [] },
    support: 'verified',
  }
}

const counts = (total) => ({
  total,
  verified: total,
  read: 0,
  forge: 0,
  unverified: 0,
  partial: 0,
  manual: 0,
  stale: 0,
  unplayable: 0,
})
const summary = (format, total) => ({
  format,
  state: 'verified',
  legal: true,
  counts: counts(total),
  zones: [{ zone: 'main', counts: counts(total) }],
  issues: 0,
  to_read: 0,
})
const report = (format, cards) => ({
  deck_hash: 'a'.repeat(64),
  coverage_hash: 'b'.repeat(64),
  format,
  legality: [],
  cards,
  summary: summary(
    format,
    cards.reduce((sum, card) => sum + card.count, 0),
  ),
})
const deck = (key, name, format, total, days) => ({
  id: key,
  name,
  format,
  created_at: ago(days + 9),
  updated_at: ago(days),
  state: 'verified',
  verified: true,
  changed: false,
  checked_at: ago(days),
  summary: summary(format, total),
  commanders: [],
  pictures: [],
})

/** The precons the bots of a Commander game draw from. */
const PRECONS = ['Arcane Wizardry', 'Draconic Domination', 'Feline Ferocity', 'Vampiric Bloodlust'].map(
  (name, index) => ({
    code: `C17-${index}`,
    name,
    set: 'C17',
    deck_type: 'Commander Deck',
    release_date: '2017-08-25',
    commanders: [],
    pictures: [],
    color_identity: ['R'],
    card_count: 100,
    format: 'commander',
    state: 'verified',
    verified: true,
    playable: true,
    summary: summary('commander', 100),
  }),
)

/** What a precon holds: one leader and the lands of the cards this account knows. */
const opened = (precon) => ({
  precon,
  issues: [],
  boards: [
    ['commander', 1, 'Goblin Guide'],
    ['main', 99, 'Mountain'],
  ].map(([board, copies, name]) => ({
    board,
    copies,
    cards: [{ name, count: copies, printing_id: null, card: hit(name), support: 'verified', reasons: [] }],
  })),
})

/** A dozen games against friends, newest first; one of two against Cy is won and one still waits for its players. */
const GAMES = [
  ['Bo', 'lobby', null, 0],
  ['Cy', 'finished', { Winner: 1 }, 1],
  ['Bo', 'finished', { Winner: 1 }, 1],
  ['Eli', 'finished', { Winner: 0 }, 2],
  ['Dee', 'finished', 'Draw', 3],
  ['Bo', 'finished', { Winner: 1 }, 5],
  ['Cy', 'finished', { Winner: 0 }, 6],
  ['Eli', 'finished', { Winner: 1 }, 8],
  ['Bo', 'finished', { Winner: 0 }, 9],
  ['Dee', 'finished', { Winner: 0 }, 12],
].map(([other, status, result, days], index) => ({
  game: `8f2c1a52-31de-4c77-9a35-0d1d3f6a7b${String(index).padStart(2, '0')}`,
  seat: 0,
  name: 'Ada',
  status,
  created_at: ago(days),
  others: [{ seat: 1, name: other, user: other.toLowerCase() }],
  result,
  reason: null,
  ...(status === 'finished' ? { replay: true } : {}),
  deck: 'Mono-Red Burn',
}))

/** Reads `4 Lightning Bolt` lines; a name that is no card is answered with the one that was meant. */
function read(text) {
  const cards = []
  const unresolved = []
  for (const line of text.split('\n')) {
    const [, count, name] = /^(\d+) (.+)$/.exec(line.trim()) ?? []
    if (name === undefined) continue
    if (KNOWN[name] !== undefined)
      cards.push({ zone: 'main', count: Number(count), printing_id: null, card: hit(name) })
    else
      unresolved.push({
        name,
        count: Number(count),
        zone: 'main',
        reason: 'unknown_card',
        message: 'no card has this name',
        suggestions: [{ oracle_id: id('Lightning Bolt'), name: 'Lightning Bolt' }],
      })
  }
  return { source: 'arena', cards, unresolved, problems: [], ignored: [] }
}

const notFound = [404, { error: 'not_found', message: 'no such resource' }]

/** The best moments of the first player of the recorded game, as their page lists them. */
const BEST = FILM.head.moments
  .filter(({ seat, kind }) => seat === 0 && kind !== 'End')
  .map((moment) => ({ game: 'g1', date: ago(2), names: FILM.head.names, moment }))

/** What a game is played on with: any step up to its last, from Ada's seat. */
const PLAY_ON = {
  seat: 0,
  until: FILM.head.total,
  why: 'The game is over here.',
  level: 'normal',
  seats: FILM.head.names.map((name, seat) => ({ seat, name, bot: false, until: FILM.head.total })),
}

/** The stats of the circle: everybody at once, the players, one of them or their best moments, two of them, a game or the choice to share. */
function stats([what, one, other]) {
  if (what === 'circle') return [200, { circle: STATS.circle, players: Object.values(STATS.players) }]
  if (what === 'players' && other === 'moments') return [200, { moments: BEST }]
  const found =
    what === 'players'
      ? one === undefined
        ? STATS.circle
        : STATS.players[one]
      : what === 'between'
        ? between(one, other)
        : what === 'games'
          ? { ...STATS.game, game: one }
          : STATS.sharing
  return found === undefined ? notFound : [200, found]
}

/** The lines of Mono-Red Burn, the deck the builder opens: `[count, name]`. */
const BURN = [
  [4, 'Goblin Guide'],
  [4, 'Lightning Bolt'],
  [4, 'Lava Spike'],
  [48, 'Mountain'],
]

/** A deck as the builder reads it, its lines from `[count, name]` pairs. */
function viewOf(listed, lines) {
  const cards = lines.map(([count, name]) => ({ zone: 'main', count, printing_id: null, card: hit(name) }))
  const checked = lines.map(([count, name]) => ({
    oracle_id: id(name),
    name,
    zone: 'main',
    count,
    support: 'verified',
    reasons: [],
  }))
  return { ...listed, notes: '', cards, check: null, report: report(listed.format, checked) }
}

const nameOf = (oracle) => Object.keys(KNOWN).find((name) => id(name) === oracle) ?? 'Mountain'

/** One page of the cards whose name holds what was searched for. */
function searched(query) {
  const words = (query.get('q') ?? '').toLowerCase()
  const cards = Object.keys(KNOWN).filter((name) => name.toLowerCase().includes(words))
  return { cards: cards.map(hit), total: cards.length, page: 1, per_page: 40 }
}

/** What is planned already, as every player reads it. */
const PLANNED = [
  { id: 'plan-1', title: 'A sound when your turn starts', kind: 'idea', mine: false },
  { id: 'plan-2', title: 'Sort decks by colour', kind: 'idea', mine: false },
]

/** Two of the circle: the fixture's own answer, else what the first holds about the other. */
function between(one, other) {
  const listed = STATS.between[`${one}/${other}`]
  const rival = STATS.players[one]?.rivals.find((each) => each.user === other)
  if (listed !== undefined || rival === undefined) return listed
  const side = (user, wins, damage, knock_outs, attacks) => {
    const rest = {
      attacks,
      attacks_all: attacks * 2,
      attacks_even: attacks,
      removal: Math.round(damage / 20),
    }
    return { ...rest, user, wins, damage, knock_outs }
  }
  return {
    version: 1,
    games: rival.games,
    allied: 0,
    neither: rival.games - rival.wins - rival.losses,
    sides: [
      side(one, rival.wins, rival.damage_to, rival.knocked_out, rival.attacks_to),
      side(other, rival.losses, rival.damage_from, rival.knocked_out_by, rival.attacks_from),
    ],
    recent: [],
  }
}

/**
 * What the account of one play answers: `[status, body]` of a call, or null for what the real server answers. A guest
 * (`signedIn: false`) has the precons alone until a sign-in, which takes any password. `left: 'running'` makes the game
 * with Bo one that is being played instead of a lobby. The bench server knows no precon, so a game made here is made there from
 * its built-in decks (`create`).
 */
export function account({ signedIn: atFirst = true, left = 'lobby' } = {}) {
  let signedIn = atFirst
  const decks = [
    deck('d1', 'Mono-Red Burn', 'freeform', 60, 1),
    deck('d2', 'Kitchen Table Elves', 'freeform', 60, 4),
    deck('d3', 'Atraxa Superfriends', 'commander', 100, 20),
  ]
  const views = new Map([['d1', viewOf(decks[0], BURN)]])
  const games = GAMES.map((game) => (game.status === 'lobby' ? { ...game, status: left } : game))
  const said = []
  const runs = structuredClone(DELVE.views)
  const guest = [401, { error: 'unauthenticated', message: 'sign in first' }]
  return {
    answer(method, path, body, query = new URLSearchParams()) {
      if (path === '/api/precons') return [200, { precons: PRECONS, judging: false }]
      const precon = PRECONS.find(({ code }) => path === `/api/precons/${code}`)
      if (precon !== undefined) return [200, opened(precon)]
      if (path === '/api/auth/me')
        return signedIn ? [200, { id: 'ada', username: 'Ada', is_admin: false }] : guest
      if (path === '/api/auth/login' && method === 'POST') {
        signedIn = true
        return [200, { id: 'ada', username: 'Ada', is_admin: false }]
      }
      if (!signedIn) return null
      if (path.startsWith('/api/stats/')) return stats(path.slice('/api/stats/'.length).split('/'))
      if (/^\/api\/feedback\/planned\/.+\/me-too$/.test(path)) return [204, null]
      if (path === '/api/feedback/planned') return [200, { planned: PLANNED }]
      if (path === '/api/feedback') {
        if (method === 'POST')
          said.unshift({
            id: `said-${said.length}`,
            me_too: false,
            kind: body.kind,
            first: body.first,
            second: body.second ?? '',
            created_at: ago(0),
            state: 'new',
            title: null,
            reason: null,
            done_in: null,
          })
        return [method === 'POST' ? 201 : 200, { left_today: 5 - said.length, closed: false, items: said }]
      }
      if (path === '/api/me/games') return [200, { games }]
      if (path === '/api/delves/content') return [200, DELVE.content]
      const run = /^\/api\/delves\/([a-z]+)(\/act)?$/.exec(path)
      if (run !== null && runs[run[1]] !== undefined) {
        if (run[2] !== undefined) runs[run[1]] = delved(runs[run[1]], body)
        return [200, runs[run[1]]]
      }
      if (path.endsWith('/play-on'))
        return [200, method === 'POST' ? { game: 'on1', seat: 0, here: [], started: false } : PLAY_ON]
      if (path.endsWith('/replay')) return [200, FILM.replay]
      if (path.endsWith('/replay/head')) return [200, FILM.head]
      if (path === '/api/me/deck-groups') return [200, { groups: [] }]
      if (path === '/api/me/favourite-precons') return [200, { codes: [] }]
      if (path === '/api/decks/import') return [200, read(body.text)]
      if (path === '/api/decks/check') {
        const names = Object.keys(KNOWN)
        // A lobby asks about a stored deck by its id alone.
        const cards = (body.cards ?? []).map((line) => ({
          oracle_id: line.oracle_id,
          name: names.find((name) => id(name) === line.oracle_id) ?? 'Mountain',
          zone: line.zone,
          count: line.count,
          support: 'verified',
          reasons: [],
        }))
        return [200, report(body.format ?? 'freeform', cards)]
      }
      if (path === '/api/decks' && method === 'POST') {
        const total = body.cards.reduce((sum, line) => sum + line.count, 0)
        const made = deck(`made-${decks.length}`, body.name, body.format, total, 0)
        const names = Object.keys(KNOWN)
        const lines = body.cards.map((line) => ({
          zone: line.zone,
          count: line.count,
          printing_id: null,
          card: hit(names.find((name) => id(name) === line.oracle_id) ?? 'Mountain'),
        }))
        const view = { ...made, notes: '', cards: lines, check: null, report: report(body.format, []) }
        decks.unshift(made)
        views.set(made.id, view)
        return [201, view]
      }
      if (path === '/api/decks') return [200, { decks }]
      const one = /^\/api\/decks\/([^/]+)$/.exec(path)
      if (one !== null && method === 'PUT' && views.has(one[1])) {
        const listed = { ...decks.find((each) => each.id === one[1]), name: body.name, format: body.format }
        const saved = viewOf(
          listed,
          body.cards.map((line) => [line.count, nameOf(line.oracle_id)]),
        )
        views.set(one[1], saved)
        return [200, saved]
      }
      if (path === '/api/cards') return [200, searched(query)]
      if (one !== null) return views.has(one[1]) ? [200, views.get(one[1])] : notFound
      return null
    },
    /** The body the bench server can make the same game from: its own decks in as many seats. */
    create: (body) => ({
      format: 'normal',
      visibility: body.visibility,
      ...(body.held === undefined ? {} : { held: body.held }),
      seats: body.seats.map((seat, index) => ({ ...seat, deck: index === 0 ? 'mono-red' : 'mono-green' })),
    }),
  }
}

/** Puts `world` before the server for every call of `page`. */
export async function answerFrom(page, world) {
  await page.route('**/api/**', async (route) => {
    const request = route.request()
    const { pathname, searchParams } = new URL(request.url())
    const text = request.postData()
    const body = text === null ? null : JSON.parse(text)
    if (pathname === '/api/games' && request.method() === 'POST')
      return route.continue({ postData: JSON.stringify(world.create(body)) })
    const found = world.answer(request.method(), pathname, body, searchParams)
    if (found === null) return route.continue()
    return route.fulfill({ status: found[0], json: found[1] })
  })
}
