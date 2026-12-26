// The marks of the table and the scenes that show them, for the paint audit (`paintAudit.ts`, `paint-marks.spec.ts`).
import type { Page, Route } from '@playwright/test'
import type { Mark, Side } from './paintAudit'

/** A card of the table, not a chip of the stack. */
const CARD = `[data-slot='table-grid'] button[data-object-id][data-size]`

/** The side of a pod and a tile that wears the seat's own colour: a line over it is measured on the other three. */
const SEAT_EDGE: readonly Side[] = ['top']

/** A badge of the table by its slot, hidden to take it away. */
const badge = (name: string, on: string): Mark => ({ name, form: 'badge', on })

/** Every mark the audit knows, by its name in docs/ui-design.md where it has one. */
export const MARKS = {
  // Whose turn it is.
  turnFrame: {
    name: 'the frame of the seat whose turn it is',
    form: 'ring',
    on: '[data-seat-area]:is([data-turn], [class*="outline-turn"])',
    off: '[data-seat-area] { outline-color: transparent !important }',
    // The shadow of the name panel darkens the ground at the top.
    open: ['top'],
  },
  turnPlate: {
    name: 'the plate under the name of the seat whose turn it is',
    form: 'look',
    on: '[data-slot="name-plate"][class*="bg-turn"]',
    off: '[data-slot="name-plate"] { background: none !important }',
    share: 0.5,
  },
  tileTurn: {
    name: 'the edge of the tile whose turn it is',
    form: 'ring',
    on: '[data-seat-tile][data-state~="active"]',
    off: '[data-seat-tile] { --tw-inset-ring-color: transparent !important }',
    // The seat's own coloured edge is at the top, and the figures stand on the foot.
    open: ['top', 'bottom'],
    meets: true,
  },
  tileFocused: {
    name: 'the ring of the tile whose board is on show',
    form: 'ring',
    on: '[data-seat-tile][aria-current]',
    off: '[data-seat-tile] { --tw-ring-color: transparent !important }',
    meets: true,
  },
  turnBadge: badge('the turn badge', '[data-slot="turn-badge"]'),
  // What a card is doing.
  tapped: badge('tapped', `${CARD}[data-tapped] [data-slot="card-status"]:has(.sr-only)`),
  status: badge('a state in words or a sign', `${CARD} [data-slot="card-status"]`),
  news: badge('what is new since your last turn', `${CARD} [data-slot="card-status"][data-tone="quiet"]`),
  sick: badge('summoning sick', `${CARD} [data-slot="card-sick"]`),
  counter: badge('counters', `${CARD} [data-slot="card-counter"]`),
  stat: badge('power and toughness', `${CARD} :is([data-slot="card-pt"], [data-slot="card-loyalty"])`),
  doing: badge('what an ability left on a card', `${CARD} [data-slot="card-doing"]`),
  grant: badge('what an attachment gives', `${CARD} [data-slot="card-grant"]`),
  byHand: badge('the rules a player carries out', `${CARD} [data-slot="card-support"]`),
  read: badge('not checked by a player', `${CARD} [data-slot="card-read"]`),
  revealed: badge('revealed', `${CARD} [data-slot="card-revealed"]`),
  handNote: badge('a note on a card', `${CARD} [data-slot="card-hand-note"]`),
  unattached: badge('unattached', `${CARD} [data-slot="card-unattached"]`),
  attachedTo: badge('attached to', `${CARD} [data-slot="card-attached-to"]`),
  pile: badge('how many a pile holds', '[data-slot="stack-count"]'),
  covered: badge('what a covered card says on its name line', '[data-slot="head-count"]'),
  coveredCounter: badge('the counters of a covered card', '[data-slot="head-counter"]'),
  strip: badge('the mana a source makes', `${CARD} [data-slot="mana-strip"]`),
  costNow: badge('what a card costs now', '[data-slot="cost-now"]'),
  foreign: {
    name: "another seat's attachment",
    form: 'ring',
    on: '[data-slot="tuck-foreign"]',
    dashed: true,
    // It frames a card in its own frame's colour: the dash is the sign.
    meets: true,
    open: ['bottom'],
  },
  phasedOut: {
    name: 'phased out',
    form: 'look',
    // A tapped picture lies on its side in the box of the card and fills a part of it.
    share: 0.25,
    on: `${CARD}[data-phased-out]`,
    off: `${CARD}[data-phased-out] { filter: none !important } ${CARD}[data-phased-out] > [data-slot="card-face"]::after { content: none !important } ${CARD}[data-phased-out] [data-slot="card-picture"] img { filter: none !important }`,
  },
  // What the question asks.
  legal: {
    name: 'legal',
    form: 'ring',
    on: `${CARD}[data-highlight="legal"]:not([data-play="ability"])`,
    off: `${CARD}[data-highlight="legal"] { box-shadow: none !important }`,
  },
  abilityOnly: {
    name: 'an ability to use',
    form: 'ring',
    on: `${CARD}[data-play="ability"]`,
    off: `${CARD}[data-play="ability"] { box-shadow: none !important } ${CARD}[data-play="ability"]::after { display: none !important }`,
  },
  chosen: {
    name: 'chosen',
    form: 'ring',
    on: `${CARD}[data-highlight="selected"]`,
    off: `${CARD}[data-highlight="selected"] { box-shadow: none !important; outline-color: transparent !important }`,
  },
  chosenCheck: badge('the check of a chosen card', `${CARD} [data-slot="chosen-mark"]`),
  dimmed: {
    name: 'dimmed',
    form: 'look',
    on: `[data-board-choice] [data-area] button[data-object-id][data-size]:not([data-highlight="legal"], [data-highlight="selected"])`,
    off: '[data-board-choice] button[data-object-id] { filter: none !important } [data-board-choice] button[data-object-id] * { opacity: 1 !important; filter: none !important } [data-board-choice] [data-slot="card-face"] { border-color: revert-layer !important }',
    share: 0.05,
  },
  target: {
    name: 'a player who can be the target',
    form: 'ring',
    on: '[data-board-choice="ChooseTargets"] :is([data-seat], [data-seat-tile])[data-defender="candidate"]',
    open: SEAT_EDGE,
    meets: true,
    off: '[data-defender] { outline-color: transparent !important }',
  },
  targetChosen: {
    name: 'the player chosen as the target',
    form: 'ring',
    on: '[data-board-choice="ChooseTargets"] :is([data-seat], [data-seat-tile])[data-defender="chosen"]',
    open: SEAT_EDGE,
    meets: true,
    off: '[data-defender] { outline-color: transparent !important }',
  },
  defender: {
    name: 'a seat that may be attacked',
    form: 'ring',
    on: '[data-board-choice="DeclareAttackers"] :is([data-seat], [data-seat-tile])[data-defender="candidate"]',
    dashed: true,
    open: SEAT_EDGE,
    meets: true,
    off: '[data-defender] { outline-color: transparent !important }',
  },
  defenderChosen: {
    name: 'the seat the attackers go to',
    form: 'ring',
    on: '[data-board-choice="DeclareAttackers"] :is([data-seat], [data-seat-tile])[data-defender="chosen"]',
    open: SEAT_EDGE,
    meets: true,
    off: '[data-defender] { outline-color: transparent !important }',
  },
  targetTag: {
    name: 'the "Target" tag of a seat',
    form: 'look',
    on: '[data-board-choice="ChooseTargets"] :is([data-seat], [data-seat-tile])[data-defender]',
    off: '[data-defender]::before { display: none !important }',
    share: 0.01,
  },
  asking: {
    name: 'the card that asks, or what set it off',
    form: 'ring',
    on: `${CARD}[data-asked-about]`,
    meets: true,
    off: `${CARD}[data-asked-about] { outline-color: transparent !important; box-shadow: none !important }`,
  },
  focus: {
    name: 'the focus of the keyboard on a card',
    form: 'ring',
    on: `${CARD}:focus-visible`,
    off: `${CARD}:focus-visible { outline-color: transparent !important }`,
    // Beside a legal card it lies on that card's gold line.
    open: ['left', 'right'],
  },
  focusTile: {
    name: 'the focus of the keyboard on a tile',
    form: 'ring',
    on: '[data-seat-tile]:focus-visible',
    off: '[data-seat-tile]:focus-visible { --tw-ring-color: transparent !important }',
  },
  picked: {
    name: 'the card the Commands panel acts on',
    form: 'ring',
    on: `${CARD}[data-picked]`,
    off: `${CARD}[data-picked] { outline-color: transparent !important }`,
    dashed: true,
  },
  // What a player's pod says.
  pileUse: badge(
    'a card of a pile that has a use',
    ':is([data-pile-card][data-use], [data-slot="pile-use"]):not([data-past])',
  ),
  // A chip that a row counts under "+N" (`data-past`) is not on the screen.
  podMark: badge(
    'an effect or a counter of a player',
    ':is([data-slot="player-effect"], [data-slot="player-counter"]):not([data-past], [data-past] *)',
  ),
  podDamage: badge(
    'the damage a commander dealt',
    '[data-slot="commander-damage"]:not([data-past], [data-past] *)',
  ),
  // Combat.
  attacked: {
    name: 'the edge of an attacked seat',
    form: 'ring',
    on: ':is([data-seat], [data-seat-tile])[data-attacked]',
    meets: true,
    off: '[data-attacked] { outline-color: transparent !important }',
  },
  attackBadge: badge('how many attack a seat', '[data-slot="attack-badge"]'),
  dealt: badge('the damage a card deals', '[data-slot="forecast-dealt"]'),
  taken: badge('the damage a card takes', '[data-slot="forecast-damage"]'),
  dies: badge('a card that dies', '[data-slot="forecast-doomed"]'),
  forecast: badge('what the top of the stack does to a card', '[data-slot="stack-forecast"]'),
  lifeForecast: badge('the life a seat will have', '[data-slot="life-forecast"]'),
  // Time and place in the turn.
  stepNow: {
    name: 'the step the turn is in, on the ladder',
    form: 'look',
    on: '[data-slot="step-ladder"] li[data-state="current"]',
    off: '[data-slot="step-ladder"] li[data-state="current"] { background: none !important; border-color: transparent !important }',
  },
  phaseNow: badge('the sign of the phase the turn is in', '[data-slot="phase-run"][data-current] > svg'),
  // The stack.
  stackTop: badge('the top of the stack', '[data-stack-chip][aria-label^="Top of the stack"]'),
  stackChip: badge(
    'a spell or ability on the stack',
    '[data-stack-chip]:not([aria-label^="Top of the stack"])',
  ),
  stackMore: badge('how many more are on the stack', '[data-slot="stack-more"]'),
  clock: badge('the time left to answer', '[data-slot="response-clock"]'),
  turnTime: badge('the time a seat has left', '[data-slot="turn-time"]'),
  bank: badge('time from the bank', '[data-slot="bank-mark"]'),
  // Seats.
  out: badge('a seat that is out of the game', '[data-slot="seat-out"]'),
  priority: badge('who has priority', '[data-slot="priority-dot"]'),
  waiting: badge('whom the game waits for', '[data-slot="waiting-mark"]'),
  away: badge('away', '[data-slot="away-mark"]'),
  crown: badge('the monarch and the initiative', '[data-slot="crown-mark"]'),
  bossChip: badge('a boss', '[data-slot="boss-chip"]'),
  spirit: badge('a Spirit', '[data-slot="spirit-mark"]'),
  team: badge('the team of a seat', '[data-slot="team-badge"]'),
  damageChip: badge('commander damage', '[data-slot="commander-damage"]'),
  playerCounter: badge('counters of a player', '[data-slot="player-counter"]'),
  playerEffect: badge('an effect on a player', '[data-slot="player-effect"]'),
  sideCount: badge('new since you looked', '[data-slot="side-count"]'),
} as const satisfies Record<string, Mark>

/** The name of a mark in `MARKS`. */
export type MarkName = keyof typeof MARKS

/**
 * The picture of a card as a printed one is built: a black border, a light name line, art that is bright on one card
 * and dark on the next, a light text box and a stat box. The cloud holds no real pictures and the audit needs none.
 */
export function cardPicture(seed: string): string {
  let hash = 7
  for (const letter of seed) hash = (hash * 31 + letter.charCodeAt(0)) % 9973
  const hue = (hash * 47) % 360
  const light = [22, 48, 78, 92][hash % 4] ?? 48
  const frame = `hsl(${hue} 35% ${hash % 3 === 0 ? 24 : 62}%)`
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="488" height="680" viewBox="0 0 488 680">` +
    `<rect width="488" height="680" rx="24" fill="#111"/><rect x="18" y="18" width="452" height="620" rx="14" fill="${frame}"/>` +
    `<rect x="30" y="30" width="428" height="44" rx="10" fill="hsl(${hue} 30% 85%)"/><rect x="42" y="42" width="190" height="20" fill="#222"/>` +
    `<circle cx="430" cy="52" r="15" fill="hsl(${hue} 60% 45%)"/><circle cx="396" cy="52" r="15" fill="#bbb"/>` +
    `<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${hue} 60% ${light}%)"/>` +
    `<stop offset="1" stop-color="hsl(${(hue + 70) % 360} 55% ${Math.max(10, light - 25)}%)"/></linearGradient></defs>` +
    `<rect x="36" y="80" width="416" height="306" fill="url(#g)"/><circle cx="250" cy="235" r="95" fill="hsl(${(hue + 180) % 360} 50% ${100 - light}%)"/>` +
    `<rect x="30" y="392" width="428" height="40" rx="8" fill="hsl(${hue} 30% 85%)"/><rect x="42" y="403" width="230" height="17" fill="#333"/>` +
    `<rect x="36" y="438" width="416" height="188" fill="hsl(${hue} 25% 90%)"/>` +
    [455, 480, 505, 530]
      .map((y) => `<rect x="50" y="${y}" width="${330 + (y % 60)}" height="11" fill="#444"/>`)
      .join('') +
    `<rect x="372" y="606" width="86" height="42" rx="10" fill="hsl(${hue} 25% 82%)"/><rect x="392" y="618" width="46" height="18" fill="#222"/></svg>`
  )
}

/** Answers the page's requests for cards and pictures, so `cards=real` draws pictures without a server. */
export async function withPictures(page: Page): Promise<void> {
  const svg = (route: Route) =>
    route.fulfill({
      contentType: 'image/svg+xml',
      body: cardPicture(
        new URL(route.request().url()).pathname + new URL(route.request().url()).searchParams.get('name'),
      ),
    })
  await page.route('**/api/images/**', svg)
  await page.route('**/api/cards/**', (route) =>
    route.fulfill({ status: 404, json: { error: 'unknown_card', message: 'none' } }),
  )
  await page.route('**/api/cards?*', (route) => {
    const name = new URL(route.request().url()).searchParams.get('q') ?? ''
    const card = {
      oracle_id: `art-${name.toLowerCase().replace(/[^a-z]+/g, '-')}`,
      name,
      mana_cost: '',
      mana_value: 0,
      type_line: 'Creature',
      support: 'verified',
      colors: [],
      color_identity: [],
      images: {},
    }
    return route.fulfill({ json: { cards: [card], total: 1, page: 1, per_page: 20 } })
  })
}
