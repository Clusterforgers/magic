/**
 * The readers' test of crowded tables: 20 tables of the development page, each with a question a player asks of a card or
 * of the table, as pictures at three sizes for each version (docs/ui-measure.md, Readers).
 *
 *   node web/bench/crowded.mjs --out <dir> --a <address of A's dev server> --b <address of B's> [--only <tables>]
 *
 * `--only` takes the pictures of these tables again into the same packets.
 */
import { chromium } from '@playwright/test'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'

/** The scene, the card the player looks at (or the control pressed), the question and what a right answer holds. */
const TABLES = [
  [
    'merged',
    'holds=1&seats=2',
    'Gemrazer',
    'Which other cards are under this Gemrazer, and what do they give it?',
    'Llanowar Elves and Arcbound Ravager; their abilities',
  ],
  [
    'until-leaves',
    'holds=1&seats=2',
    'Banisher Priest',
    'Which card does this Banisher Priest hold, and what happens to that card when the Priest leaves?',
    'Serra Angel; it comes back',
  ],
  [
    'hideaway',
    'holds=1&seats=4',
    'Mosswort Bridge',
    'Which card is hidden under this Mosswort Bridge?',
    'Craterhoof Behemoth',
    -1,
  ],
  [
    'imprint',
    'doing=1&seats=4',
    'Isochron Scepter',
    'Which card does this Isochron Scepter hold?',
    'Counterspell',
  ],
  [
    'their-exile',
    'doing=1&seats=2',
    'Gonti',
    'What is exiled with this card, and do you know which card it is?',
    'one face-down card; no, you may not see it',
  ],
  [
    'copy',
    'holds=1&seats=2',
    'Shivan Dragon',
    'Which card is this really, printed on the card itself?',
    'Clone',
  ],
  [
    'copy-crowd',
    'doing=1&seats=4',
    'Craterhoof Behemoth',
    'Which card is this really, printed on the card itself?',
    'Clone',
    -1,
  ],
  [
    'face-down',
    'holds=1&seats=2',
    'Willbender',
    'What do your opponents see of this card?',
    'a face-down card, not which one it is',
  ],
  ['token', 'holds=1&seats=2', '2 × Pest', 'What happens when this token dies?', 'you gain 1 life'],
  [
    'vow',
    'doing=1&seats=2',
    'Hill Giant',
    'Why is this Hill Giant 5/5, and whom can it not attack?',
    'Vow of Duty gives +2/+2; it cannot attack you (Alice)',
    -1,
  ],
  [
    'four-hung',
    'holds=1&seats=4',
    'Thalia',
    'Why is this creature 7/2?',
    'Rancor +2/+0, Vow of Duty +2/+2, Skullclamp +1/-1 (two of the three are enough)',
  ],
  [
    'counters',
    'doing=1&seats=4',
    'Arcbound Ravager',
    'Why is this creature 3/3 and which other counters does it have?',
    'three +1/+1 counters; shield, stun (2), oil (4), flying (two of them are enough)',
  ],
  [
    'frog',
    'doing=1&seats=2',
    'Kitchen Finks',
    'Why is this creature 1/1, and until when?',
    'Turn to Frog; until end of turn',
  ],
  [
    'stolen',
    'doing=1&seats=2',
    'Shivan Dragon',
    'Whose card is this, and until when do you control it?',
    "Bo's; until end of turn",
  ],
  [
    'aura',
    'holds=1&seats=2',
    'Pacifism',
    'Which permanent does this Aura hang on, and what does it do to it?',
    "Hill Giant; it can't attack or block",
  ],
  [
    'aura-steals',
    'doing=1&seats=4',
    'Control Magic',
    'Which permanent does this Aura hang on?',
    'Frost Titan',
  ],
  [
    'saga',
    'holds=1&seats=2',
    'Binding the Old Gods',
    'What does this card do next?',
    'chapter II: search for a Forest and put it onto the battlefield tapped',
  ],
  [
    'class',
    'holds=1&seats=4',
    'Ranger Class',
    'Which level is this card, and what does the next one cost?',
    'level 1; {1}{G}',
  ],
  ['turn', 'seats=4', null, 'Whose turn is it, and who may act now?', "Bo's turn; you (Alice) have priority"],
  [
    'lasting',
    'doing=1&seats=4',
    'button[data-slot="table-standing"]',
    'What does Silence do, whose is it and until when?',
    "Bo, Cy and Dee can't cast spells; yours (Alice's); until end of turn",
  ],
]
const SIZES = { wide: [1400, 900], low: [1280, 720], phone: [390, 844] }

const { values: options } = parseArgs({
  options: {
    out: { type: 'string' },
    a: { type: 'string' },
    b: { type: 'string' },
    only: { type: 'string' },
  },
})
if (!options.out || !options.a || !options.b)
  throw new Error('usage: crowded.mjs --out <dir> --a <url> --b <url>')
const out = path.resolve(options.out)
mkdirSync(path.join(out, 'answers'), { recursive: true })
const browser = await chromium.launch({
  executablePath:
    process.env.CHROMIUM_PATH ??
    (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined),
})

/** Opens the table and looks at its card: the pointer rests on it, a finger taps it. */
async function picture(url, table, size, file) {
  const [, query, target, , , nth = 0] = table
  const [width, height] = SIZES[size]
  const touch = size === 'phone'
  const page = await browser.newPage({
    viewport: { width, height },
    hasTouch: touch,
    isMobile: touch,
    reducedMotion: 'reduce',
  })
  await page.goto(`${url}/dev/table?${query}`)
  await page.waitForSelector('[data-object-id]', { timeout: 60_000 })
  await page.waitForTimeout(1000)
  if (target !== null) {
    const css = target.startsWith('button')
      ? target
      : target
          .split('|')
          .map((name) => `button[data-object-id][aria-label^="${name}"]`)
          .join(',')
    const found = page.locator(css)
    // On a phone your lands wait behind their own button.
    if ((await found.count()) === 0)
      await page.locator('button[aria-label^="Show Alice\'s lands"]').first().tap()
    const card = nth < 0 ? found.last() : found.first()
    await card.scrollIntoViewIfNeeded({ timeout: 8000 })
    if (touch) {
      await card.tap({ position: { x: 8, y: 8 } })
      await page.waitForTimeout(500)
      // The first tap on a pile spreads it.
      if (!target.startsWith('button') && !(await page.getByTestId('card-preview').isVisible()))
        await page
          .locator(css.replace('2 × ', ''))
          .first()
          .tap({ position: { x: 8, y: 8 } })
    } else if (target.startsWith('button')) await card.click()
    else {
      const box = await card.boundingBox()
      await page.mouse.move(box.x + 12, box.y + 8, { steps: 3 })
    }
    await page.waitForTimeout(700)
  }
  await page.screenshot({ path: file })
  await page.close()
}

// Each packet has a table once, the versions and sizes mixed, and its file names say nothing.
const cells = Object.keys(SIZES).flatMap((size, s) =>
  ['a', 'b'].flatMap((side, v) =>
    TABLES.map((table, t) => ({ table, size, side, packet: ((t + s + 3 * v) % 6) * 2 + (t % 2) })),
  ),
)
const packets = new Map()
cells.forEach((cell) => packets.set(cell.packet, [...(packets.get(cell.packet) ?? []), cell]))
const key = []
const work = [...packets].flatMap(([number, list]) =>
  list
    .sort((x, y) => x.table[0].localeCompare(y.table[0]))
    .map((cell, at) => ({ ...cell, number, file: path.join(out, `p${number}`, `${at + 1}.png`) })),
)
for (const number of packets.keys()) mkdirSync(path.join(out, `p${number}`), { recursive: true })
const taken =
  options.only === undefined ? work : work.filter((cell) => options.only.split(',').includes(cell.table[0]))
await Promise.all(
  [0, 1, 2].map(async (worker) => {
    for (let at = worker; at < taken.length; at += 3) {
      const cell = taken[at]
      await picture(options[cell.side], cell.table, cell.size, cell.file).catch((fault) =>
        console.log(cell.table[0], cell.size, cell.side, String(fault).slice(0, 160)),
      )
    }
  }),
)
await browser.close()
for (const { table, size, side, number, file } of work)
  key.push({ packet: number, file, table: table[0], size, side, question: table[3], right: table[4] })
writeFileSync(path.join(out, 'key.json'), JSON.stringify(key, null, 1))
for (const number of packets.keys())
  writeFileSync(
    path.join(out, `p${number}.txt`),
    `You see pictures of a website where friends play the card game Magic: The Gathering. You know the card game; you have never seen this site. You are the player called Alice. In most pictures you are looking closely at one card, shown large; the site draws no card pictures here.\nFor each picture: look at it (Read tool on its path) and answer its question in one short sentence from what the picture shows alone, not from what you know of the cards. If the picture does not say it, answer "not shown". Look at no other file.\n\n${key
      .filter((one) => one.packet === number)
      .map((one) => `- ${one.file}\n  Question: ${one.question}`)
      .join(
        '\n',
      )}\n\nWrite your answers with the Write tool to ${path.join(out, 'answers', `p${number}.json`)} as a JSON object from the picture's file name to your answer, then reply "done".\n`,
  )
console.log(`${key.length} pictures in ${packets.size} packets under ${out}`)
