// Goal: every mark the table draws is really painted: against the picture without it each ring stands out by 3:1 on every side, each badge is whole, uncovered and readable and each look changes its card, in light and dark, with card pictures and without, on a desktop, a small window and a phone; two rings that can meet on one card differ by more than their colour; and the audit itself fails a mark that is covered, cut, faint or missing.
import { expect, test } from './test'
import type { Page } from '@playwright/test'
import { alike, arrowFaults, arrowsOf, faultsOf, heldAt, paintsOf, tagAsked } from './paintAudit'
import type { Mark, Paint } from './paintAudit'
import { MARKS, withPictures } from './paintMarks'
import type { MarkName } from './paintMarks'
import { DEV_WEB_URL } from './ports'

// `/dev/table` is on the dev server alone.
test.use({ baseURL: DEV_WEB_URL })

const DESKTOP = { width: 1400, height: 900 }
const LAPTOP = { width: 1280, height: 720 }
const PHONE = { width: 390, height: 844 }

interface Look {
  theme: 'dark' | 'light'
  pictures: boolean
  size: typeof DESKTOP
}

/** Opens a scene of the dev table in one look of it. */
async function scene(page: Page, query: string, { theme, pictures, size }: Look): Promise<void> {
  await page.addInitScript(
    ([name, images]) => {
      localStorage.setItem('theme', name)
      localStorage.setItem('mtg.cardImages', images)
    },
    [theme, pictures ? 'on' : 'text'] as const,
  )
  if (pictures) await withPictures(page)
  await page.setViewportSize(size)
  await page.goto(`/dev/table?${query}${pictures ? '&cards=real' : ''}`)
  await expect(page.locator('[data-seat-area]').first()).toBeVisible()
  // A narrow pod keeps the pictures of its chips hidden.
  if (pictures)
    await expect(page.locator('[data-slot="card-picture"]').filter({ visible: true }).first()).toBeVisible()
  await tagAsked(page)
}

const NAMES = Object.keys(MARKS) as MarkName[]
const ALL: readonly Mark[] = NAMES.map((name) => MARKS[name])

/** What cannot be seen of the marks in view, and the names of those that were there. */
async function audit(page: Page): Promise<{ faults: string[]; seen: MarkName[] }> {
  const paints = await paintsOf(page, ALL)
  return {
    faults: [...paints].flatMap(([mark, all]) => all.flatMap((paint) => faultsOf(mark, paint))),
    seen: NAMES.filter((name) => paints.has(MARKS[name])),
  }
}

/** Each scene with the marks it must show: a scene that lost its mark proves nothing. */
const SCENES: [string, string, MarkName[]][] = [
  ['a duel on your turn', 'seats=2&turn=you', ['turnFrame', 'turnPlate', 'tapped', 'stat', 'covered']],
  ['six seats in combat', 'seats=6&states=1', ['turnFrame', 'attacked', 'attackBadge', 'status', 'counter']],
  ['an attack', 'seats=4&prompt=attack', ['legal', 'dimmed', 'defenderChosen', 'stepNow', 'phaseNow']],
  ['a crowded stack', 'seats=4&crowd=1', ['stackTop', 'stackMore']],
  ['a clock that runs', 'seats=2&prompt=priority-clock', ['clock', 'stackTop', 'stackChip']],
  ['seats that are out', 'seats=6&alone=1', ['out']],
  ['a card that is phased out', 'seats=2&turn=you&phased=1&permanents=10', ['phasedOut']],
  ['targets', 'seats=4&prompt=targets', ['legal', 'target']],
  ['a trigger that asks', 'seats=2&turn=you&prompt=ask-may', ['asking']],
  ['a turn with a choice of plays', 'seats=4&prompt=priority-main', ['legal', 'turnFrame']],
  ['a boss fight', 'boss=0&rework=2', ['turnFrame']],
  ['a pod with all it can say', 'seats=2&pod=uses.exile.effects.damage', ['pileUse', 'podMark', 'podDamage']],
  ['cards that hold something', 'seats=2&holds=1', ['status', 'doing', 'grant', 'foreign']],
  ['what is new since your last turn', 'seats=4&turn=you&news=1', ['news', 'turnFrame']],
  ['cards that are doing something', 'seats=4&doing=1', ['status', 'doing', 'counter', 'pile']],
]

const LOOKS: Look[] = [
  { theme: 'dark', pictures: false, size: DESKTOP },
  { theme: 'dark', pictures: true, size: LAPTOP },
  { theme: 'light', pictures: true, size: DESKTOP },
  { theme: 'light', pictures: false, size: PHONE },
]

for (const [name, query, wanted] of SCENES) {
  for (const look of LOOKS) {
    const how = `${look.theme}, ${look.pictures ? 'pictures' : 'text'}, ${look.size.width} px`
    test(`every mark of ${name} can be seen (${how})`, async ({ page }) => {
      await scene(page, query, look)
      const { faults, seen } = await audit(page)
      expect(faults).toEqual([])
      // A phone shows one board at a time, so only the wide screens must show every mark of the list.
      if (look.size !== PHONE && !look.pictures) expect(seen).toEqual(expect.arrayContaining(wanted))
    })
  }
}

for (const [name, query] of [
  ['combat of four seats', 'seats=4'],
  ['a crowd of attackers', 'seats=4&crowd=1'],
  ['a boss fight', 'boss=1'],
] as const)
  for (const look of LOOKS)
    test(`every arrow of ${name} can be followed (${look.theme}, ${look.pictures ? 'pictures' : 'text'}, ${look.size.width} px)`, async ({
      page,
    }) => {
      await scene(page, query, look)
      const arrows = await arrowsOf(page)
      expect(arrows.length).toBeGreaterThan(0)
      expect(arrows.flatMap(arrowFaults)).toEqual([])
    })

/** Moments of the endless pulses (900 ms there, 900 ms back), long after every other motion is over. */
const MOMENTS = [90_000, 90_450, 90_900]

for (const ms of MOMENTS)
  test(`a mark that moves can be seen ${ms - 90_000} ms into its pulse`, async ({ page }) => {
    await scene(page, 'seats=2&turn=you&prompt=ask-may', { theme: 'dark', pictures: false, size: DESKTOP })
    const paints = await paintsOf(page, ALL, 12, '', heldAt(ms))
    expect([...paints].flatMap(([mark, all]) => all.flatMap((paint) => faultsOf(mark, paint)))).toEqual([])
    expect(paints.has(MARKS.asking)).toBe(true)
  })

test('reduced motion takes no mark away', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await scene(page, 'seats=4&prompt=attack', { theme: 'dark', pictures: false, size: DESKTOP })
  const { faults, seen } = await audit(page)
  expect(faults).toEqual([])
  expect(seen).toEqual(expect.arrayContaining(['turnFrame', 'legal', 'defender', 'defenderChosen']))
})

/** How much alike two rings may be drawn: the bands they paint around a card. */
const MOST_ALIKE = 0.75

const first = (paints: Map<Mark, Paint[]>, mark: Mark): Paint => {
  const paint = paints.get(mark)?.[0]
  if (paint === undefined) throw new Error(`${mark.name} is not in view`)
  return paint
}

for (const theme of ['dark', 'light'] as const) {
  test(`the rings that can meet on a card differ by more than colour (${theme})`, async ({ page }) => {
    await scene(page, 'seats=2&turn=you&prompt=attack', { theme, pictures: false, size: DESKTOP })
    const cards = page.locator('[data-area="own"] button[data-object-id][data-highlight="legal"]')
    const legal = first(await paintsOf(page, [MARKS.legal], 1), MARKS.legal)

    await cards.first().focus()
    await page.keyboard.press('ArrowRight')
    const focus = first(await paintsOf(page, [MARKS.focus], 1), MARKS.focus)
    expect(faultsOf(MARKS.focus, focus)).toEqual([])
    expect(alike(legal, focus)).toBeLessThan(MOST_ALIKE)

    await page.keyboard.press('Enter')
    await expect(page.locator('button[data-highlight="selected"]').first()).toBeVisible()
    const paints = await paintsOf(page, [MARKS.chosenCheck], 1)
    // The chosen card has a check beside its wider ring.
    expect(faultsOf(MARKS.chosenCheck, first(paints, MARKS.chosenCheck))).toEqual([])
  })
}

/** A page of one card with one mark, whole or broken in one way. */
const card = (style: string, inside = '') =>
  `<body style="margin:0;background:#04140c"><div style="padding:40px"><div class="card" style="position:relative;width:100px;height:140px;background:#223;${style}">${inside}</div></div></body>`

const RING: Mark = {
  name: 'a ring',
  form: 'ring',
  on: '.card',
  off: '.card { box-shadow: none !important }',
}
const BADGE: Mark = { name: 'a badge', form: 'badge', on: '.badge' }
const LOOK: Mark = { name: 'a look', form: 'look', on: '.card', off: '.card { opacity: 1 !important }' }
const GOLD = 'box-shadow:0 0 0 2px #04140c,0 0 0 5px #f0b840;'
const badge = (style: string) =>
  `<span class="badge" style="position:absolute;left:8px;top:8px;width:40px;height:16px;background:#eee;color:#111;font:700 12px/16px sans-serif;${style}">Tap</span>`

/** A mark, the page that wears it and what the audit must say, null where it can be seen. */
const PROOFS: [string, Mark, string, RegExp | null][] = [
  ['a whole ring', RING, card(GOLD), null],
  ['a ring its own shadow replaced', RING, card('box-shadow:0 2px 6px #0006;'), /painted over 0 %/],
  ['a faint ring', RING, card('box-shadow:0 0 0 3px #f0b84022;'), /painted over 0 %/],
  [
    'a ring cut off on one side',
    RING,
    `<div style="overflow:hidden;margin-left:40px;width:200px"><div style="margin-left:-40px">${card(GOLD)}</div></div>`,
    /left side/,
  ],
  [
    'a ring in the colour of the frame it touches',
    RING,
    card('outline:4px solid #f0b840;outline-offset:-4px;box-shadow:0 0 0 3px #f0b840;'),
    /melts/,
  ],
  ['a whole badge', BADGE, card('', badge('')), null],
  [
    'a badge under another box',
    BADGE,
    card(
      '',
      `${badge('')}<i style="position:absolute;left:24px;top:0;width:76px;height:40px;background:#223"></i>`,
    ),
    /in view/,
  ],
  ['a badge cut by its card', BADGE, card('overflow:hidden;', badge('left:80px;')), /in view/],
  ['a badge nobody can read', BADGE, card('', badge('color:#ccc;')), /stands out/],
  ['a dimmed card', LOOK, card('opacity:.4;', badge('width:80px;height:120px;')), null],
  ['a card that is not dimmed', LOOK, card('', badge('')), /changes 0 %/],
]

test('the audit judges an arrow that melts into the table', async ({ page }) => {
  const arrow = (colour: string) =>
    `<body style="margin:0;background:#04140c"><div data-slot="combat-overlay" style="position:absolute;inset:0"><svg width="400" height="300"><g class="combat-group" data-line="attack:1"><path class="combat-line" d="M 20 20 L 300 200" stroke="${colour}" stroke-width="3" fill="none"/><path class="combat-head" d="M 300 200 L 290 200 L 298 190 Z" fill="${colour}"/></g></svg></div></body>`
  await page.setContent(arrow('#f0b840'))
  expect((await arrowsOf(page)).flatMap(arrowFaults)).toEqual([])
  await page.setContent(arrow('#0a2016'))
  expect((await arrowsOf(page)).flatMap(arrowFaults).join()).toMatch(/0 % of its line.*its head/)
})

for (const [name, mark, html, fault] of PROOFS) {
  test(`the audit judges ${name}`, async ({ page }) => {
    await page.setContent(html)
    const paints = (await paintsOf(page, [mark])).get(mark) ?? []
    expect(paints).toHaveLength(1)
    const said = paints.flatMap((paint) => faultsOf(mark, paint)).join('\n')
    if (fault === null) expect(said).toBe('')
    else expect(said).toMatch(fault)
  })
}
