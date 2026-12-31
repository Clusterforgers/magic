/** Pure split of the table's height in boss mode: the boss's side, the other heroes' row and your board, each by what it draws. */
import { ALLY_STRIP_PX, BOSS_SPAN, TILE_LINE_PX } from './layout'
import { POD_CRAMPED_PX } from './cornerFit'
import { CARD_RUNGS, GROW_SHARE, padded, rungAtMost as drawnRung } from './holdFit'
import { LANE_LIMITS, highestRung, ladderOf, laneHeight } from './laneFit'
import type { LaneCounts, LaneLimits } from './laneFit'

/** The most of the boards' room the boss's side takes. */
export const BOSS_SIDE_MOST = 0.5
/** The boss's cards are this share of yours: you play from your board, so its cards are the larger. */
export const BOSS_SCALE = 0.85
/** An ally's column takes at least this many shares of the party's row, as for a board of that many permanents. */
export const ALLY_MIN_SHARE = 4
/**
 * The boss's cards are held at this share of yours at the least while yours grow, and the minions' at this share of the
 * boss's where the room allows; a held boss under it gives way. A step of the card ladder under it leaves 0.6.
 */
export const BOSS_FAIR_SHARE = 0.66
/** The allies' cards are held at this share of yours at the least, the boss growing only into what that leaves. */
export const ALLY_SHARE = 0.6
/** The allies' cards are held larger, up to yours, while that leaves your card this share of what it is beside them at `ALLY_SHARE`. */
export const ALLY_YIELD = 1
/** The party's row of boards is shown from this height in px; under it the heroes are a strip of tiles. */
export const ALLY_ROW_MIN_PX = 120

/** The height of the party's row when no ally has a permanent: the tiles in their frames. */
export const ALLY_LINE_PX = 68
/** The height of your row when you have no permanent and no card to play: your pod as a line. */
export const OWN_LINE_PX = 72
/** What your row keeps in a room too small for every board, in px: one band of small cards, before the other heroes' tiles take two lines. */
export const OWN_BAND_PX = 72
/** What an empty board of yours that still has a hand keeps room for: a few lands, as on any early turn. */
export const OWN_READY_COUNTS: LaneCounts = { lands: 3, creatures: 1, other: 0 }
/** What the boss's board keeps room for while its side has no permanent: as yours with a hand, so its first ones move no row. */
export const BOSS_READY_COUNTS: LaneCounts = OWN_READY_COUNTS
/** The least height of a pod column beside a board that has permanents, in px. */
export const POD_MIN_PX = 104
/**
 * The least height of your pod column in boss mode, in px: a pod with every part (`planPod`), whose untapped sources and
 * pool read on a line each above its piles, so none scrolls away.
 */
export const OWN_POD_PX = 240

/** A board of the split: the width of its lanes, its boxes, and what its frame draws above the lanes in px. */
export interface BossBoard {
  width: number
  counts: LaneCounts
  /** What the board's frame spends above its lanes (a minion's pod line); 0 when left out. */
  head?: number
}

/** What `splitBoss` needs: the room of all three and the boards inside them. */
export interface BossSplitInput {
  /** The height the boss's side and the party's rows share in px. */
  room: number
  /** The boss's board first, then each minion's. */
  boss: readonly BossBoard[]
  /** What the boss's row spends besides its lanes: the abilities, frames and padding. */
  bossChrome: number
  /** The least height of the boss's row where it has permanents: the pod column beside the board. */
  bossFloor: number
  /** The other heroes' boards; none for a party of one. */
  allies: readonly BossBoard[]
  /** What the party's row spends besides its lanes: tile, frames and padding. */
  allyChrome: number
  /** Your board. */
  own: BossBoard
  /** What your row spends besides your lanes: padding. */
  ownChrome: number
  /** Your hand holds cards that will land on your board, so an empty board keeps room (`OWN_READY_COUNTS`). */
  ownReady: boolean
  /** The least height of your row where it has permanents: the pod column beside the board. */
  ownFloor: number
  /** The space between the allies' row and your board. */
  gap: number
}

/** The heights of the three and the card widths they were chosen for. */
export interface BossSplit {
  /** The boss's side. */
  opponents: number
  /** The party: the allies' row, the gap and your board. */
  own: number
  /** The allies' row (`ALLY_STRIP_PX` where the heroes are a strip of tiles, `TILE_LINE_PX` where it is one line); 0 without allies. */
  band: number
  /** The boss's card and yours, in px; 0 where nothing fits or no board has a permanent. */
  bossCard: number
  heroCard: number
}

const finite = (value: number): number => (Number.isFinite(value) ? Math.max(0, value) : 0)

/** The boxes of a board's lanes, the measure of what it shows. */
export const permanentsIn = (counts: LaneCounts): number => counts.lands + counts.creatures + counts.other

/** The shares of the party's row for allies with these boards: by what each shows, at least `ALLY_MIN_SHARE`. */
export function allyShares(allies: readonly LaneCounts[]): number[] {
  return allies.map((counts) => Math.max(ALLY_MIN_SHARE, permanentsIn(counts)))
}

/**
 * The shares of the boss's side's lanes, the boss's board first, then each minion's: by what each shows, the boss's
 * at least `BOSS_SPAN` times `ALLY_MIN_SHARE` and a minion's at least `ALLY_MIN_SHARE`, so a minion as full as the boss
 * draws cards as large rather than cramped in a narrow column.
 */
export function sideShares(theirs: readonly LaneCounts[]): number[] {
  return theirs.map((counts, at) =>
    Math.max(at === 0 ? BOSS_SPAN * ALLY_MIN_SHARE : ALLY_MIN_SHARE, permanentsIn(counts)),
  )
}

/** A minion's lanes keep at least this width in px while the boss's board widens over its share. */
export const MINION_LANES_LEAST_PX = 200
/** The lanes' width in px a minion's pod takes on one line; a narrower board draws it as two lines, the figures in one row. */
export const MINION_LINE_PX = 680
/** What a minion's two-line pod adds to the head of its one-line pod, in px. */
export const MINION_ROWS_PX = 14
/** Whether a minion's pod keeps to two lines (`SeatPanel` `oneRow`) over lanes `width` px wide, so its head has a known height. */
export const minionOneRow = (width: number): boolean => width > 0 && width < MINION_LINE_PX
/** The minions' cards stay at least this many px under the boss's, so the boss stands out. */
export const MINION_GAP_PX = 10
/** The step in px of the search for the boss's board's width. */
const WIDTH_STEP_PX = 8

/** The highest rung of the card ladder at or under `card`. */
function rungAtMost(card: number, limits: LaneLimits): number {
  const { at, rungs } = ladderOf(limits)
  const step = Math.max(1, at(1) - at(0))
  return Math.max(0, Math.min(rungs, Math.floor((card - at(0)) / step)))
}

/**
 * The least card the allies draw beside your `card`: the smallest rung a board steps to (`CARD_RUNGS`) at or over
 * `ALLY_SHARE` of the rung your card draws, so the drawn allies keep the share, and never under that share of `card`
 * on the ladder; at most `card`.
 */
export function allyLeast(card: number, limits: LaneLimits = LANE_LIMITS): number {
  const floor = Math.round(limits.minWidth)
  const wanted = drawnRung(card, floor) * ALLY_SHARE
  const rung = [...CARD_RUNGS].reverse().find((each) => each >= wanted) ?? card
  return Math.min(card, Math.max(floor, rung, shareOf(card, ALLY_SHARE, limits)))
}

/** `share` of `card` on the ladder, never under its floor. */
function shareOf(card: number, share: number, limits: LaneLimits): number {
  const { at } = ladderOf(limits)
  return at(rungAtMost(Math.floor(card * share), limits))
}

/** The boss's board's height at a width and card: its lanes, never under the room of its first permanents. */
const bossNeed = (board: BossBoard, width: number, card: number, limits: LaneLimits): number =>
  finite(board.head ?? 0) +
  Math.max(laneHeight(width, board.counts, card, limits), laneHeight(width, BOSS_READY_COUNTS, card, limits))

/** The lane widths of the boss's side with the boss's board `width` wide: the minions share the rest as their given widths do. */
function widthsWith(boards: readonly BossBoard[], width: number): number[] {
  const total = boards.reduce((sum, board) => sum + finite(board.width), 0)
  const minions = boards.slice(1)
  const weight = minions.reduce((sum, board) => sum + finite(board.width), 0)
  const rest = Math.max(0, total - width)
  return [
    width,
    ...minions.map((board) =>
      weight > 0 ? (rest * finite(board.width)) / weight : rest / Math.max(1, minions.length),
    ),
  ]
}

/** The tallest minion's board at a card with the boss's board `width` wide. */
function minionsNeed(boards: readonly BossBoard[], width: number, card: number, limits: LaneLimits): number {
  const widths = widthsWith(boards, width)
  return Math.max(
    0,
    ...boards.slice(1).map((board, at) => {
      const width = widths[at + 1] ?? 0
      // A minion's pod is two lines in a narrow board.
      const head = finite(board.head ?? 0) + (minionOneRow(width) ? MINION_ROWS_PX : 0)
      return head + laneHeight(width, board.counts, card, limits)
    }),
  )
}

/**
 * The least lanes' height of the boss's side with the boss's cards `lead` and its minions' `card` wide, and the boss's
 * board's width for it: the boss's board widens from its share (never narrows) while that lowers the side, the minions
 * keeping `MINION_LANES_LEAST_PX` each.
 */
function sideNeed(
  boards: readonly BossBoard[],
  lead: number,
  card: number,
  limits: LaneLimits,
): { height: number; width: number } {
  const first = boards[0]
  if (first === undefined) return { height: 0, width: 0 }
  const least = finite(first.width)
  const total = boards.reduce((sum, board) => sum + finite(board.width), 0)
  const minions = boards.length - 1
  const steps =
    minions === 0
      ? 0
      : Math.max(0, Math.floor((total - minions * MINION_LANES_LEAST_PX - least) / WIDTH_STEP_PX))
  const widthAt = (step: number): number => least + step * WIDTH_STEP_PX
  const heights = (step: number): [number, number] => [
    bossNeed(first, widthAt(step), lead, limits),
    minionsNeed(boards, widthAt(step), card, limits),
  ]
  // The boss's board needs less as it widens and the minions more: the least of the taller lies where they cross.
  let low = 0
  let high = steps
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    const [boss, theirs] = heights(middle)
    if (boss <= theirs) high = middle
    else low = middle + 1
  }
  const tallest = (step: number): number => Math.max(...heights(step))
  const step = low > 0 && tallest(low - 1) < tallest(low) ? low - 1 : low
  return { height: tallest(step), width: widthAt(step) }
}

/** The boss's side as drawn: the boss's card, its minions' card and the lane widths, the boss's board first. */
export interface SideFit {
  lead: number
  card: number
  widths: number[]
}

/**
 * The boss's side in a lanes' height: the largest boss's card up to `most` that fits with the minions at their fair
 * share of it (`BOSS_FAIR_SHARE`, never under the ladder's floor), the boss's board as narrow as that card allows (never
 * under its share), and the minions' card in the rest, at most `BOSS_SCALE` of the boss's.
 */
function fitSide(boards: readonly BossBoard[], height: number, most: number, limits: LaneLimits): SideFit {
  const { at, rungs } = ladderOf(limits)
  const given = boards.map((board) => finite(board.width))
  const first = boards[0]
  if (first === undefined) return { lead: 0, card: 0, widths: given }
  const fair = (lead: number): number => shareOf(lead, BOSS_FAIR_SHARE, limits)
  const top = Math.min(rungs, rungAtMost(most, limits))
  // Minions that do not fit even at the floor leave the boss its share and its own fit there.
  if (sideNeed(boards, at(0), at(0), limits).height > height) {
    const alone = (rung: number): boolean => bossNeed(first, finite(first.width), at(rung), limits) <= height
    return { lead: at(highestRung(top, alone)), card: at(0), widths: given }
  }
  const lead = at(
    highestRung(top, (rung) => sideNeed(boards, at(rung), fair(at(rung)), limits).height <= height),
  )
  if (boards.length === 1) return { lead, card: lead, widths: given }
  const widest = sideNeed(boards, lead, fair(lead), limits).width
  const least = finite(first.width)
  const steps = Math.max(0, Math.floor((widest - least) / WIDTH_STEP_PX))
  // The narrowest board of the boss that draws its card: the minions take the rest.
  let low = 0
  let high = steps
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (bossNeed(first, least + middle * WIDTH_STEP_PX, lead, limits) <= height) high = middle
    else low = middle + 1
  }
  const width = least + low * WIDTH_STEP_PX
  const widths = widthsWith(boards, width)
  const minions = (rung: number): boolean => minionsNeed(boards, width, at(rung), limits) <= height
  const card = at(
    highestRung(rungAtMost(Math.min(Math.floor(lead * BOSS_SCALE), lead - MINION_GAP_PX), limits), minions),
  )
  return { lead, card, widths }
}

/**
 * Splits `room` between the boss's side, the allies' row and your board so that every board draws as large a card as
 * the room holds: your card is the largest rung of the ladder at which the three fit with the boss's card held at
 * `BOSS_FAIR_SHARE` of it and the allies' at their share (`allyLeast`); the boss then grows into what is left, up to `BOSS_SCALE`
 * of your card and `BOSS_SIDE_MOST` of the room, its minions at `BOSS_FAIR_SHARE` of its card and its board widened
 * over theirs as far as that lowers the side (`sideNeed`). The boss's side without permanents keeps the room of
 * `BOSS_READY_COUNTS`; an ally's board or yours without permanents takes one line (`ALLY_LINE_PX`, `OWN_LINE_PX`), and
 * a hand that will fill an empty board of yours keeps your row. What is left goes to the allies' row and yours in
 * proportion to what they need. Without a fit at the floor the boss takes what it needs there up to its cap, your row
 * what it needs there, and the allies the rest: a strip of tiles where low.
 */
export function splitBoss(input: BossSplitInput, limits: LaneLimits = LANE_LIMITS): BossSplit {
  const room = finite(input.room)
  const { at, rungs } = ladderOf(limits)
  const cap = room * BOSS_SIDE_MOST
  const need = (boards: readonly BossBoard[], card: number): number =>
    Math.max(
      0,
      ...boards.map((board) => finite(board.head ?? 0) + laneHeight(board.width, board.counts, card, limits)),
    )
  const bossShows = input.boss.some((board) => permanentsIn(board.counts) > 0)
  const allyShows = input.allies.some((board) => permanentsIn(board.counts) > 0)
  const ownShows = permanentsIn(input.own.counts) > 0
  const ownKeeps = ownShows || input.ownReady
  const ownBoard: BossBoard = ownShows ? input.own : { ...input.own, counts: OWN_READY_COUNTS }
  const gap = input.allies.length === 0 ? 0 : finite(input.gap)
  // The boss's row with its board's cards `boss` wide and its minions' at their share of them.
  const bossRows = new Map<number, number>()
  const bossRow = (boss: number): number => {
    const known = bossRows.get(boss)
    if (known !== undefined) return known
    const side = sideNeed(input.boss, boss, shareOf(boss, BOSS_FAIR_SHARE, limits), limits).height
    const row = Math.min(cap, Math.max(finite(input.bossFloor), finite(input.bossChrome) + side))
    bossRows.set(boss, row)
    return row
  }
  const allyRow = (card: number): number =>
    input.allies.length === 0
      ? 0
      : allyShows
        ? finite(input.allyChrome) + need(input.allies, card)
        : ALLY_LINE_PX
  const ownRow = (card: number): number =>
    ownKeeps
      ? Math.max(finite(input.ownFloor), finite(input.ownChrome) + need([ownBoard], card))
      : OWN_LINE_PX
  const floor = at(0)
  // Your card grows first, the boss's held meanwhile at its fair share of it and the allies' at `least` px up to
  // yours, never under `ALLY_SHARE` of yours: your largest rung for allies held so, or null where none fits. Beside
  // your row as a line the allies' card is the heroes' card. Beside minions the boss keeps `MINION_GAP_PX` over the
  // floor they can fall to, so it stands over them.
  const standout = input.boss.length > 1 ? floor + MINION_GAP_PX : floor
  const fair = (card: number): number => Math.max(standout, shareOf(card, BOSS_FAIR_SHARE, limits))
  const lead = (card: number): number => Math.max(standout, shareOf(card, BOSS_SCALE, limits))
  const allyAt = (least: number, card: number): number =>
    ownKeeps ? Math.min(card, Math.max(least, allyLeast(card, limits))) : card
  const yours = (least: number): number | null => {
    const total = (rung: number): number =>
      bossRow(fair(at(rung))) + allyRow(allyAt(least, at(rung))) + gap + ownRow(at(rung))
    return total(0) <= room ? highestRung(rungs, (each) => total(each) <= room) : null
  }
  // The rows for allies held at `least`: yours at your card, theirs, and the boss's grown into what the two leave, up
  // to `BOSS_SCALE` of your card.
  const rows = (
    least: number,
  ): { card: number; allies: number; own: number; boss: number; lead: number } | null => {
    const rung = yours(least)
    if (rung === null) return null
    const card = at(rung)
    const allies = allyRow(allyAt(least, card))
    const own = ownRow(card)
    const budget = room - (allies + gap + own)
    const boss = at(highestRung(rungAtMost(lead(card), limits), (each) => bossRow(at(each)) <= budget))
    return { card, allies, own, boss: bossRow(boss), lead: boss }
  }
  const shared = rows(floor)
  // Nothing fits at the floor: each row takes its share of what it needs there.
  if (shared === null) {
    return squeezed(room, [bossRow(floor), allyRow(floor), ownRow(floor)], cap, input, allyShows, gap)
  }
  // The allies hold the largest card that leaves yours `ALLY_YIELD` of what it is beside allies at their share and
  // the boss's its card there, or `BOSS_SCALE` of yours.
  const yields = (rung: number): boolean => {
    const held = rows(at(rung))
    return (
      held !== null &&
      held.lead >= Math.min(shared.lead, lead(held.card)) &&
      held.card >= shared.card * ALLY_YIELD
    )
  }
  const { card, allies, own, boss } = rows(at(highestRung(rungs, yields))) ?? shared
  const spare = Math.max(0, room - (boss + allies + gap + own))
  // The allies' row grows first, towards your card; then only a row that draws permanents grows, a line stays a line
  // and your row takes the rest.
  const first = allyShows ? Math.min(spare, Math.max(0, allyRow(card) - allies)) : 0
  const grown = allies + first
  const wantA = allyShows ? grown : 0
  const wantO = ownKeeps ? own : 0
  const band =
    input.allies.length === 0
      ? 0
      : wantA + wantO === 0
        ? allies
        : grown + ((spare - first) * wantA) / (wantA + wantO)
  const side = fitSide(input.boss, boss - finite(input.bossChrome), lead(card), limits)
  return {
    opponents: boss,
    own: room - boss,
    band,
    bossCard: bossShows ? side.lead : 0,
    heroCard: anyShown(bossShows, allyShows, ownShows) ? card : 0,
  }
}

const anyShown = (...shown: boolean[]): boolean => shown.some(Boolean)

/** The room split by what each row needs at the floor, the boss's at most `cap`; the allies a strip of tiles where their row is low. */
function squeezed(
  room: number,
  needs: readonly [number, number, number],
  cap: number,
  input: BossSplitInput,
  allyShows: boolean,
  gap: number,
): BossSplit {
  const [boss, allies, own] = needs
  const least = allyShows ? ALLY_ROW_MIN_PX : ALLY_LINE_PX
  // The boss's side gives way, down to a pod column that keeps its chips (`POD_CRAMPED_PX`), where the allies' least row and your pod column need the room.
  const partyLeast = (allies === 0 ? 0 : least + gap) + Math.min(own, finite(input.ownFloor))
  const floor = Math.min(boss, finite(input.bossFloor) + POD_CRAMPED_PX - POD_MIN_PX)
  const opponents = Math.min(cap, boss, Math.max(floor, room - partyLeast))
  const party = Math.max(0, room - opponents)
  const rest = Math.max(0, party - gap)
  // Your board is where you play: it keeps what it needs at the floor first, and the allies' row takes the rest.
  const scaled = allies === 0 ? 0 : rest - Math.min(own, Math.max(0, rest - least))
  const low = scaled < least || rest - scaled < OWN_BAND_PX
  const strip = rest - ALLY_STRIP_PX < OWN_BAND_PX ? TILE_LINE_PX : ALLY_STRIP_PX
  const band = input.allies.length === 0 ? 0 : low ? Math.min(strip, rest) : scaled
  return { opponents, own: party, band, bossCard: 0, heroCard: 0 }
}

/**
 * `splitBoss`, holding the rows of `held` while the room is the same, every board still fits its row at the held
 * cards, and no fresh split gives the heroes or the boss a card `GROW_SHARE` larger even with one permanent more in
 * every lane: one permanent more or less then moves no row. A split without cards (empty boards, nothing fits) is
 * never held.
 */
export function holdBoss(
  input: BossSplitInput,
  held: BossSplit | null,
  limits: LaneLimits = LANE_LIMITS,
): BossSplit {
  const fresh = splitBoss(input, limits)
  const room = finite(input.room)
  const cardless = (split: BossSplit): boolean => split.heroCard === 0 || split.bossCard === 0
  if (held === null || cardless(held) || cardless(fresh)) return fresh
  if (Math.abs(held.opponents + held.own - room) > 0.5) return fresh
  // Your pod column is held whole: a held row under its floor gives way to a fresh one that keeps it.
  const ownBoard = (split: BossSplit): number =>
    split.own - split.band - (input.allies.length === 0 ? 0 : finite(input.gap))
  const floor = finite(input.ownFloor)
  if (ownBoard(held) < floor && ownBoard(fresh) > ownBoard(held)) return fresh
  const need = (board: BossBoard, card: number): number =>
    finite(board.head ?? 0) + laneHeight(board.width, board.counts, card, limits)
  const most = (boards: readonly BossBoard[], card: number): number =>
    Math.max(0, ...boards.map((board) => need(board, card)))
  const gap = input.allies.length === 0 ? 0 : finite(input.gap)
  // What each row lacks for its boards at a card (the allies at their share of yours); the boss's row may be capped
  // and a row squeezed, so a held row serves at a card while it lacks no more there than the fresh split's row does at
  // the fresh card.
  const bossShort = (split: BossSplit, card: number): number =>
    finite(input.bossChrome) +
    sideNeed(input.boss, card, shareOf(card, BOSS_FAIR_SHARE, limits), limits).height -
    split.opponents
  const heroShort = (split: BossSplit, card: number): number =>
    Math.max(
      input.allies.length === 0
        ? 0
        : finite(input.allyChrome) + most(input.allies, allyLeast(card, limits)) - split.band,
      finite(input.ownChrome) + need(input.own, card) - (split.own - split.band - gap),
    )
  const bossSlack = Math.max(0, bossShort(fresh, fresh.bossCard)) + 1
  const heroSlack = Math.max(0, heroShort(fresh, fresh.heroCard)) + 1
  const { at, rungs } = ladderOf(limits)
  const bossFits = (rung: number): boolean => bossShort(held, at(rung)) <= bossSlack
  const heroFits = (rung: number): boolean => heroShort(held, at(rung)) <= heroSlack
  if (!bossFits(0) || !heroFits(0)) return fresh
  const heroCard = at(highestRung(rungs, heroFits))
  const bossCard = Math.min(at(highestRung(rungs, bossFits)), shareOf(heroCard, BOSS_SCALE, limits))
  const more = (board: BossBoard): BossBoard => ({ ...board, counts: padded(board.counts) })
  const roomy = splitBoss(
    { ...input, boss: input.boss.map(more), allies: input.allies.map(more), own: more(input.own) },
    limits,
  )
  const better = (card: number, now: number, wider: number): boolean =>
    card * (1 + GROW_SHARE) < now && card * (1 + GROW_SHARE) < wider
  // A held boss under its fair share of the heroes' card gives way to a fresh split that draws it larger.
  const unfair = bossCard < heroCard * BOSS_FAIR_SHARE * (1 - GROW_SHARE / 2) && fresh.bossCard > bossCard
  const grows =
    unfair ||
    better(heroCard, fresh.heroCard, roomy.heroCard) ||
    better(bossCard, fresh.bossCard, roomy.bossCard)
  return grows ? fresh : { ...held, heroCard, bossCard }
}

/**
 * The boss's side as `split` draws it: the boss's board takes up to `BOSS_SCALE` of the card your board draws in its
 * row (never under `bossCard`), widened over its minions' share as far as that card needs, and the minions draw the
 * largest card their rest of the row holds. No card (each board its own fit) where the side has none.
 */
export function sideFit(input: BossSplitInput, split: BossSplit, limits: LaneLimits = LANE_LIMITS): SideFit {
  if (split.bossCard === 0)
    return { lead: 0, card: 0, widths: input.boss.map((board) => finite(board.width)) }
  const { at, rungs } = ladderOf(limits)
  const gap = input.allies.length === 0 ? 0 : finite(input.gap)
  const counts = permanentsIn(input.own.counts) > 0 ? input.own.counts : OWN_READY_COUNTS
  const room = split.own - split.band - gap - finite(input.ownChrome)
  const own = at(highestRung(rungs, (rung) => laneHeight(input.own.width, counts, at(rung), limits) <= room))
  const most = Math.max(split.bossCard, Math.floor(Math.max(split.heroCard, own) * BOSS_SCALE))
  return fitSide(input.boss, split.opponents - finite(input.bossChrome), most, limits)
}
