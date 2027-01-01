/**
 * The ways from an idea to a deck in a game, as a player walks them. Each takes the shortest path the version offers, so
 * one script walks an old page and a new one; what a version does not offer ends its way.
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { locate } from '../lib/page.mjs'

const LISTS = path.resolve(import.meta.dirname, '../../../crates/mtg-testkit/tests/fixtures/decks')
/** A Commander list of the repository: its commander and `[count, name]` of every other card. */
function listOf(file) {
  const [head, cards] = readFileSync(path.join(LISTS, file), 'utf8').split('Deck\n')
  const counts = new Map()
  for (const line of cards.trim().split('\n')) {
    const [, count, name] = /^(\d+) (.*)$/.exec(line)
    counts.set(name, (counts.get(name) ?? 0) + Number(count))
  }
  return {
    commander: head.trim().split('\n').at(-1).replace(/^1 /, ''),
    cards: [...counts].map(([name, n]) => [n, name]),
  }
}
const RANKS = listOf('precon_wretched_ranks.arena.txt')
const ANGELS = listOf('precon_calling_all_angels.arena.txt')

const SEARCH = 'css input[placeholder^="Search by name"]'
const inDeck = (name) => `css [data-slot="result-body"]:has-text("${name}"):has-text("in deck")`

/** On a narrow page the search and the deck take turns. */
async function side(walk, name) {
  const button = walk.page
    .getByRole('button', { name: new RegExp(`^${name}`) })
    .and(walk.page.locator('[aria-pressed]'))
    .first()
  if (!(await button.isVisible())) return
  if ((await button.getAttribute('aria-pressed')) === 'false')
    await walk.press(name === 'Deck' ? 'css [data-travel-target="deck"]' : 'button Search')
}

/** Adds `name` from the search: the whole name typed, then its row or Enter. */
async function add(walk, name) {
  await side(walk, 'Search')
  await walk.press(`${SEARCH} = ${name}`)
  const row = locate(walk.page, `button Add ${name} to main deck`)
  const none = locate(walk.page, 'button Clear search').first()
  await row.or(none).first().waitFor({ timeout: 8000 })
  if (!(await row.isVisible())) {
    walk.note(`${name} is not found: the filter of an earlier search still stands`)
    await walk.picture('nothing found')
    await walk.press('button Clear search')
    await walk.press(`${SEARCH} = ${name}`)
    await row.waitFor({ timeout: 8000 })
  }
  if (walk.size.touch) await walk.press(`button Add ${name} to main deck`)
  else await walk.press('key Enter')
  await locate(walk.page, inDeck(name)).waitFor({ timeout: 4000 })
}

/** Sets the line of `name` to `count`, from the one copy it has: typed where a version takes a number. */
async function setCount(walk, name, count) {
  await side(walk, 'Deck')
  if (await walk.has(`css input[aria-label="Copies of ${name}"]`, 800)) {
    await walk.press(`css input[aria-label="Copies of ${name}"] = ${count}`)
    await walk.press('key Enter')
    return
  }
  for (let at = 1; at < count; at += 1) await walk.press(`button Add one ${name}`)
}

async function save(walk) {
  await walk.press('button Save|Save the deck')
  await walk.page
    .getByText(/^(All changes saved\.|Saved)$/)
    .filter({ visible: true })
    .first()
    .waitFor({ timeout: 10_000 })
}

/** Plays the deck that is open and waits for the opening hand. */
async function into(walk) {
  await side(walk, 'Deck')
  await walk.press('button Play this deck|Save and play this deck')
  if (await walk.has('button Start game', 2500)) await walk.press('button Start game')
  await walk.page.locator('[data-region="hand"]').first().waitFor({ timeout: 20_000 })
  await walk.picture('in the game')
}

/** What the deck's page says of its rules and its cards, for the record. */
async function told(walk, name) {
  await walk.picture(name)
  for (const slot of ['import-check', 'legality', 'check-counts'])
    if (await walk.page.locator(`[data-slot="${slot}"]`).first().isVisible())
      walk.note(`${name}, ${slot}: ${await walk.words(`[data-slot="${slot}"]`)}`)
}

/** The ids of cards by name, from the card search. */
async function idsOf(walk, names) {
  const ids = new Map()
  for (const name of names) {
    const { cards } = await walk.call('GET', `/api/cards?q=${encodeURIComponent(name)}`)
    const card = cards.find((one) => one.name === name || one.name.startsWith(`${name} //`))
    if (card === undefined) throw new Error(`no card ${name}`)
    ids.set(name, card.oracle_id)
  }
  return ids
}

/** Stores a deck of this player beside the page. */
async function stored(walk, { name, format = 'commander', commanders, cards, sideboard = [] }) {
  const ids = await idsOf(walk, [...commanders, ...[...cards, ...sideboard].map(([, card]) => card)])
  const line =
    (zone) =>
    ([count, card]) => ({ zone, oracle_id: ids.get(card), printing_id: null, count })
  return walk.call('POST', '/api/decks', {
    name,
    format,
    notes: '',
    cards: [
      ...commanders.map((card) => line('commander')([1, card])),
      ...cards.map(line('main')),
      ...sideboard.map(line('sideboard')),
    ],
  })
}

/** A Commander deck of 100 cards, from an empty one into a game. */
async function build(walk) {
  await walk.account()
  await walk.open('/decks')
  await walk.press('button New deck')
  await walk.picture('new deck')
  await walk.press('field Name = Lantern Parade')
  await walk.press('button Create deck')
  await walk.page.waitForURL(/\/decks\/.+/)
  await walk.picture('the empty deck')
  // The commander first, as the page asks for it.
  await side(walk, 'Deck')
  await walk.press('button Find a commander')
  await walk.picture('finding a commander')
  await walk.press(`${SEARCH} = ${RANKS.commander}`)
  const lead = `button Make ${RANKS.commander} the commander`
  if (await walk.has(lead, 1000)) await walk.press(lead)
  else {
    await walk.press(`button Add ${RANKS.commander} to another part of the deck`)
    await walk.press('menuitem Commander')
  }
  await walk.page.locator('[data-commander]').first().waitFor({ state: 'attached', timeout: 8000 })
  for (const [count, name] of RANKS.cards) {
    await add(walk, name)
    if (count > 1) await setCount(walk, name, count)
    if (name === 'Bad Moon') await walk.picture('a few cards in')
  }
  await side(walk, 'Deck')
  await told(walk, 'built')
  await save(walk)
  await into(walk)
}

/** Ten cards of a precon changed for ten others, into a game. */
const OUT = [
  'Army of the Damned',
  'Bad Moon',
  'Cryptbreaker',
  'Mutilate',
  'Necrotic Hex',
  'Go for the Throat',
  'Noxious Ghoul',
  'Sign in Blood',
  'Mind Stone',
  'Barren Moor',
]
const IN = [
  'Blood Artist',
  'Abyssal Persecutor',
  'Massacre Girl',
  'Doom Blade',
  'Liliana Vess',
  'Toxic Deluge',
  'Abhorrent Overlord',
  'Thought Vessel',
  'Murder',
  'Abattoir Ghoul',
]
async function swap(walk, out, into_) {
  await side(walk, 'Deck')
  for (const name of out) await walk.press(`button Remove one ${name}`)
  for (const name of into_) await add(walk, name)
}
async function precon(walk) {
  await walk.account()
  await walk.open('/precons')
  await walk.press('button Details of Gravetide')
  await walk.picture('the precon')
  const copy = 'button Change cards*'
  if (!(await walk.has(copy))) throw new Error("nothing on the page makes the precon a deck of one's own")
  await walk.press(copy)
  await walk.page.waitForURL(/\/decks\/.+/)
  await walk.picture('the copy')
  await swap(walk, OUT, IN)
  await told(walk, 'changed')
  await save(walk)
  await into(walk)
}

/** A pasted list of a hundred lines with five faults: a wrong name, a wrong count, no such set, a second commander, a sideboard. */
export const FAULTY = [
  'Commander',
  `1 ${ANGELS.commander}`,
  '1 Lyra Dawnbringer',
  '',
  'Deck',
  ...ANGELS.cards
    .filter(([, name]) => name !== 'Lyra Dawnbringer' && name !== 'Plains')
    .map(([count, name]) =>
      name === 'Serra Avenger'
        ? '1 Sera Avengar'
        : name === 'Sol Ring'
          ? '3 Sol Ring'
          : name === 'Mind Stone'
            ? '1 Mind Stone (QQQ) 12'
            : `${count} ${name}`,
    ),
  ...Array.from({ length: 32 }, () => '1 Plains'),
  '',
  'Sideboard',
  '1 Wrath of God',
  '1 Disenchant',
].join('\n')
async function paste(walk) {
  await walk.account()
  await walk.open('/decks')
  await walk.press('button Import deck')
  await walk.press(`css #import-text << ${FAULTY.replaceAll('\n', '|')}`)
  await walk.page.getByText('Review the list').waitFor()
  await told(walk, 'the review')
  walk.note(`the review says: ${await walk.words('[role="dialog"]')}`)
  const use = 'css [data-use="Serra Avenger"]'
  if (await walk.has(use)) await walk.press(use)
  await walk.picture('the name mended')
  await walk.press('button Save deck')
  await walk.page.waitForURL(/\/decks\/.+/)
  await told(walk, 'saved')
  await mended(walk)
  await told(walk, 'mended')
  await save(walk)
  await into(walk)
}

/** Mends what is wrong with the open deck: with the button beside each issue where the page has one, else by hand. */
async function mended(walk) {
  await side(walk, 'Deck')
  for (let tries = 0; tries < 12; tries += 1) {
    const fix = walk.page.locator('[data-fix]').filter({ visible: true }).first()
    if ((await fix.count()) === 0) break
    await walk.press('css [data-fix]')
    await walk.page.waitForTimeout(900)
  }
  const issues = await walk.page.locator('[data-slot="legality"] li').allInnerTexts()
  for (const issue of issues) walk.note(`left by hand: ${issue}`)
  for (const name of ['Lyra Dawnbringer']) {
    const out = `button Remove ${name} from the command zone`
    if (issues.some((issue) => /commander/i.test(issue)) && (await walk.has(out, 600))) {
      await walk.press(out)
      await add(walk, name)
      await side(walk, 'Deck')
    }
  }
  for (const name of ['Sol Ring', 'Wrath of God']) {
    const issue = issues.find((one) => one.includes(name))
    if (issue === undefined) continue
    const over = Number(/(\d+) cop/i.exec(issue)?.[1] ?? 2)
    for (let at = 1; at < over; at += 1) await walk.press(`button Remove one ${name}`)
  }
}

/** A deck in the list is marked: why, and what mends it. */
async function mend(walk) {
  await walk.account()
  const cards = RANKS.cards.filter(([, name]) => !['Bad Moon', 'Mutilate'].includes(name))
  await stored(walk, {
    name: 'Salt and Ashes',
    commanders: [RANKS.commander],
    cards: [...cards, [2, 'Cryptbreaker'], [1, 'Lightning Bolt'], [1, 'Time Walk']].filter(
      ([count, name]) => !(name === 'Cryptbreaker' && count === 1),
    ),
  })
  await walk.open('/decks')
  walk.note(`the row says: ${await walk.words('main li')}`)
  await walk.press('link Edit Salt and Ashes')
  await told(walk, 'why')
  await side(walk, 'Deck')
  for (let tries = 0; tries < 8; tries += 1) {
    if (!(await walk.has('css [data-fix]', 900))) break
    await walk.press('css [data-fix]')
    await walk.page.waitForTimeout(900)
  }
  for (const name of ['Cryptbreaker', 'Lightning Bolt', 'Time Walk']) {
    const line = walk.page.locator('[data-slot="legality"] li', { hasText: name })
    if ((await line.count()) > 0) await walk.press(`button Remove one ${name}`)
  }
  await walk.page.waitForTimeout(1200)
  // What is still short is filled with two cards; a page that offers the missing lands has done it.
  if (await walk.page.locator('[data-slot="legality"]').first().isVisible())
    for (const name of ['Bad Moon', 'Mutilate']) await add(walk, name)
  await side(walk, 'Deck')
  await walk.page.waitForTimeout(1200)
  await told(walk, 'mended')
  await save(walk)
}

/** Plays a game with the deck until it is given up after `turns` passes, outside what is counted. */
async function lost(walk, passes) {
  const { page } = walk
  for (let at = 0; at < passes; at += 1) {
    const keep = page.getByRole('button', { name: /^Keep/ }).first()
    if (await keep.isVisible().catch(() => false)) await keep.click().catch(() => undefined)
    else await page.keyboard.press('Space').catch(() => undefined)
    await page.waitForTimeout(350)
  }
}

/** After a lost game: which cards did nothing, and three of them swapped. */
async function tune(walk) {
  await walk.account()
  await stored(walk, { name: 'Lantern Parade', commanders: [RANKS.commander], cards: RANKS.cards })
  await walk.open('/decks')
  await walk.page.getByRole('button', { name: 'Play Lantern Parade' }).first().click()
  const start = walk.page.getByRole('button', { name: 'Start game' })
  await start.waitFor({ timeout: 5000 })
  // A duel ends when the player gives up; at a larger table the others play on.
  await walk.page.getByRole('radio', { name: '2', exact: true }).check()
  await start.click()
  await walk.page.locator('[data-region="hand"]').first().waitFor({ timeout: 20_000 })
  await lost(walk, 50)
  const [, game] = /game\/([^/#?]+)/.exec(walk.page.url())
  walk.note(`the game ${game} was given up`)
  await walk.concede()
  await walk.page
    .locator('[data-slot="end-awards"], [data-slot="replay-open"]')
    .first()
    .waitFor({ timeout: 20_000 })
  await walk.page.waitForTimeout(2500)
  await walk.picture('the end')
  walk.begin()
  const deck = 'css [data-slot="tune-deck"]'
  if (await walk.has(deck, 3000)) await walk.press(deck)
  else {
    await walk.press('link Decks')
    await walk.press('link Edit Lantern Parade')
  }
  await walk.page.waitForURL(/\/decks\/.+/)
  await walk.page.waitForTimeout(1500)
  await walk.picture('the deck after the game')
  const idle = walk.page.locator('[data-slot="idle-cards"]')
  if (await idle.first().isVisible())
    walk.note(`the page says: ${await walk.words('[data-slot="idle-cards"]')}`)
  else walk.note('no page says which cards did nothing: the replay is the only place to look')
  // The page's own list first, then cards the player knows did little.
  const named = (await idle.getByRole('button', { name: /^Take out / }).allInnerTexts()).length
  const held = []
  for (let at = 0; at < Math.min(named, 3); at += 1) {
    const button = idle.getByRole('button', { name: /^Take out / }).first()
    held.push((await button.getAttribute('aria-label')).replace('Take out ', ''))
    await walk.press(`button Take out ${held.at(-1)}`)
  }
  await swap(walk, OUT.filter((name) => !held.includes(name)).slice(0, 3 - held.length), IN.slice(0, 3))
  await save(walk)
  await into(walk)
}

/** A stored deck into a game: against bots, and into a lobby with a friend. */
async function play(walk) {
  await walk.account()
  await stored(walk, { name: 'Lantern Parade', commanders: [RANKS.commander], cards: RANKS.cards })
  await walk.open('/')
  await walk.press('link Decks')
  await walk.press('button Play Lantern Parade')
  await walk.picture('who to play')
  if (await walk.has('button Start game', 2500)) await walk.press('button Start game')
  await walk.page.locator('[data-region="hand"]').first().waitFor({ timeout: 20_000 })
  await walk.picture('in the game')
}

/** A guest: what may be done without an account, from the Decks entry to a game with a changed precon. */
async function guest(walk) {
  await walk.open('/')
  await walk.picture('the front page')
  await walk.press('link Precons')
  await walk.press('button Details of Gravetide')
  await walk.picture('the precon')
  const copy = 'button Sign in to change cards'
  if (await walk.has(copy)) {
    await walk.press(copy)
    await walk.page.waitForTimeout(1200)
    await walk.picture('a guest who changes cards')
    walk.note(`a guest is told: ${await walk.words('main')}; ${walk.page.url()}`)
    await walk.page.goBack()
    await walk.page.waitForTimeout(800)
  } else walk.note('a guest cannot change a precon, and nothing says so')
  const shown = 'css [role="dialog"] button[aria-label="Play Gravetide"]'
  await walk.press((await walk.has(shown, 800)) ? shown : 'button Play Gravetide')
  await walk.picture('who to play')
  if (await walk.has('field Your name', 2000)) await walk.press('field Your name = Mira')
  await walk.press('button Start game')
  await walk.page.locator('[data-region="hand"]').first().waitFor({ timeout: 20_000 })
  await walk.picture('in the game')
}

export const WAYS = { build, precon, paste, mend, tune, play, guest }
