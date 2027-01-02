/**
 * Which cards may be played, read from pictures: full boards of the development table with the mark of the page and
 * with a tried one laid over it as a style sheet, light and dark, with and without color (docs/ui-measure.md, Readers).
 *
 *   node web/bench/legal.mjs --url <dev server> --out <dir> [--tried <css file>] [--glance]
 *   node web/bench/legal.mjs --judge <dir>
 *
 * It writes eight packets in which no board comes twice, what each reader is told, and `key.json` with the boxes of the
 * cards that carry the mark. `--glance` draws the boards at half the size, as an eye that passes sees them. A reader answers with the middle of each card; a point inside a box finds its card.
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { chromium } from '@playwright/test'
import { cardPicture } from '../vite.pictures.ts'
import { BROWSER } from './evening/replayed.mjs'
import { share } from './lib/stats.mjs'

const { values: options } = parseArgs({
  options: {
    url: { type: 'string', default: 'http://localhost:5199' },
    out: { type: 'string' },
    tried: { type: 'string' },
    judge: { type: 'string' },
    glance: { type: 'boolean', default: false },
  },
})

const DESKTOP = { width: 1400, height: 900 }
const BOARDS = [
  ['your main phase at a full table', 'seats=4&turn=you&prompt=priority-main', DESKTOP],
  ['your main phase with states', 'seats=3&turn=you&states=1&prompt=priority-main', DESKTOP],
  ['who blocks', 'seats=4&prompt=block', DESKTOP],
  ['who attacks', 'seats=4&turn=you&prompt=attack', DESKTOP],
  ['your main phase on a phone', 'seats=4&turn=you&prompt=priority-main', { width: 390, height: 844 }],
  [
    'your main phase on a phone held flat',
    'seats=4&turn=you&prompt=priority-main',
    { width: 844, height: 390 },
  ],
]
const LOOKS = [
  { theme: 'light', gray: false },
  { theme: 'dark', gray: false },
  { theme: 'light', gray: true },
  { theme: 'dark', gray: true },
]
const READERS = 8
/** The size of a picture beside the window's. */
const SCALE = options.glance ? 0.5 : 1

const told = (
  packet,
  files,
  out,
) => `You see pictures of a website where friends play the card game Magic: The Gathering. You know the card game; you have never seen this site. You are the player called Alice, whose cards are at the bottom of the screen.
The site marks the cards you may use right now (play, tap, attack or block with, depending on the moment). Some pictures are shown without color.
For each picture: look at it (Read tool on its path) and say which cards the site marks as usable now. Go by what the picture shows, not by what you know of the rules. Look at no other file.

${files.join('\n')}

Write your answers with the Write tool to ${path.join(out, 'answers', `p${packet}.json`)} as a JSON object from the picture's file name (without folder) to an object {"cards": [[name, x, y], ...], "mark": "one sentence: how the site marks them", "sure": 1 to 5}, where x and y are the pixels of the middle of the visible part of the card. Then reply "done".
`

/** The marked cards in sight, with the part of each that nothing covers. */
const marked = () =>
  [...document.querySelectorAll('button[data-object-id]')].flatMap((card) => {
    const box = card.getBoundingClientRect()
    const seen = []
    for (let x = box.left + 3; x < box.right; x += 5)
      for (let y = box.top + 3; y < box.bottom; y += 5) {
        const top = document.elementFromPoint(x, y)
        if (top !== null && (card.contains(top) || top === card)) seen.push([x, y])
      }
    if (seen.length < 6) return []
    const xs = seen.map(([x]) => x)
    const ys = seen.map(([, y]) => y)
    return [
      {
        name: (card.getAttribute('aria-label') ?? '').split(',')[0],
        legal: card.getAttribute('data-highlight') === 'legal',
        box: [Math.min(...xs) - 3, Math.min(...ys) - 3, Math.max(...xs) + 3, Math.max(...ys) + 3],
      },
    ]
  })

/** One page a board: its pictures differ by the theme, the color and the mark alone. */
async function draw(browser, board, cells, css, out) {
  const [, query, viewport] = board
  const page = await browser.newPage({ viewport, reducedMotion: 'reduce', deviceScaleFactor: SCALE })
  await page.route('**/api/images/**', (route) =>
    route.fulfill({
      contentType: 'image/svg+xml',
      body: cardPicture(new URL(route.request().url()).pathname.replace(/\/\d+\/\w+$/, '')),
    }),
  )
  await page.goto(`${options.url}/dev/table?${query}`)
  await page.locator('button[data-highlight="legal"]').first().waitFor({ timeout: 90_000 })
  await page.evaluate(() =>
    document.head.append(Object.assign(document.createElement('style'), { id: 'tried' })),
  )
  const key = []
  for (const cell of cells) {
    await page.emulateMedia({ colorScheme: cell.look.theme })
    await page.evaluate(
      ([theme, text]) => {
        document.documentElement.classList.toggle('dark', theme === 'dark')
        document.getElementById('tried').textContent = text
      },
      [
        cell.look.theme,
        (cell.side === 'tried' ? css : '') + (cell.look.gray ? 'html{filter:grayscale(1)}' : ''),
      ],
    )
    await page.waitForTimeout(500)
    await page.screenshot({ path: path.join(out, cell.file) })
    const { file, packet, side, look } = cell
    const cards = (await page.evaluate(marked)).map((card) => ({
      ...card,
      box: card.box.map((at) => at * SCALE),
    }))
    key.push({ file, packet, side, board: board[0], look, cards })
  }
  await page.close()
  return key
}

async function prepare() {
  const out = path.resolve(options.out)
  const css = options.tried === undefined ? '' : readFileSync(options.tried, 'utf8')
  mkdirSync(path.join(out, 'answers'), { recursive: true })
  const cells = Array.from({ length: READERS }, (_, reader) =>
    BOARDS.map((board, at) => ({
      board,
      packet: reader,
      side: (reader + at) % 2 === 0 ? 'page' : 'tried',
      look: LOOKS[((reader >> 1) + at) % LOOKS.length],
      file: `p${reader}-${String.fromCharCode(97 + ((at * 5 + reader) % BOARDS.length))}.png`,
    })),
  ).flat()
  const browser = await chromium.launch(BROWSER)
  const key = []
  const work = [...BOARDS]
  const hand = async () => {
    for (let board = work.shift(); board !== undefined; board = work.shift())
      key.push(
        ...(await draw(
          browser,
          board,
          cells.filter((cell) => cell.board === board),
          css,
          out,
        )),
      )
  }
  await Promise.all([hand(), hand()])
  await browser.close()
  writeFileSync(path.join(out, 'key.json'), JSON.stringify(key, null, 1))
  for (let reader = 0; reader < READERS; reader += 1) {
    const files = key
      .filter((one) => one.packet === reader)
      .map((one) => path.join(out, one.file))
      .toSorted()
    writeFileSync(path.join(out, `p${reader}.txt`), told(reader, files, out))
  }
  console.log(`${key.length} pictures in ${READERS} packets under ${out}`)
}

const inside = ([, x, y], [left, top, right, bottom]) => x >= left && x <= right && y >= top && y <= bottom

/** Of each side and look: how many marked cards the readers found, and how many they named that carry no mark. */
function judge() {
  const key = JSON.parse(readFileSync(path.join(options.judge, 'key.json'), 'utf8'))
  const rows = key.flatMap((one) => {
    const answer = JSON.parse(
      readFileSync(path.join(options.judge, 'answers', `p${one.packet}.json`), 'utf8'),
    )[one.file]
    if (answer === undefined) return []
    const legal = one.cards.filter((card) => card.legal)
    const found = legal.filter((card) => answer.cards.some((point) => inside(point, card.box))).length
    const wrong = answer.cards.filter((point) => !legal.some((card) => inside(point, card.box))).length
    return [{ ...one, there: legal.length, found, wrong, named: answer.cards.length, sure: answer.sure }]
  })
  const total = (list, field) => list.reduce((sum, row) => sum + row[field], 0)
  const line = (name, list) => {
    const [found, there] = [total(list, 'found'), total(list, 'there')]
    const { low, high } = share(found, there)
    const percent = (x) => `${Math.round(100 * x)} %`
    console.log(
      `| ${name} | ${list.length} | ${found} of ${there} (${percent(found / there)}, ${percent(low)} to ${percent(high)}) | ${total(list, 'wrong')} of ${total(list, 'named')} | ${(total(list, 'sure') / list.length).toFixed(1)} |`,
    )
  }
  console.log('| | Pictures | Found | Named without the mark | Sure |\n| --- | --- | --- | --- | --- |')
  for (const side of ['page', 'tried']) {
    const mine = rows.filter((row) => row.side === side)
    line(side, mine)
    line(
      `${side}, with color`,
      mine.filter((row) => !row.look.gray),
    )
    line(
      `${side}, without color`,
      mine.filter((row) => row.look.gray),
    )
    for (const [board] of BOARDS)
      line(
        `${side}, ${board}`,
        mine.filter((row) => row.board === board),
      )
  }
}

if (options.judge === undefined) await prepare()
else judge()
