/** Pure layout of the table: the sizes of its regions for a window, the mode for a seat count, and who is drawn where. */
import type { PlayerId } from '@/protocol/generated'
import type { DockForm } from './dockLayout'
import { handRowPx } from './handFit'

/**
 * Grid mode draws every opponent's battlefield; focus mode draws one large and the others as tiles; boss mode (a
 * co-op fight against a boss) draws the boss's side on top and the party together at the bottom.
 */
export type TableMode = 'grid' | 'focus' | 'boss'

/**
 * How the opponents are arranged: one wide board beside a pod column, columns of one-line pods, a tile strip and one
 * board, or the boss's side (the boss wide, its minions beside it).
 */
export type SeatShape = 'duel' | 'columns' | 'focus' | 'boss'

/** The two sides of a co-op fight against a boss: the boss's seat and every seat of its side, the boss first. */
export interface BossSides {
  boss: PlayerId
  enemies: readonly PlayerId[]
}

/** Up to this many seats a table starts in grid mode. */
export const GRID_MAX_SEATS = 4
/** From this many seats cards are drawn in the compact variant. */
export const COMPACT_FROM_SEATS = 8
/** The most columns grid mode uses; more opponents wrap onto further rows. */
export const GRID_MAX_COLUMNS = 3

/** What the default focus is chosen from. */
export interface FocusContext {
  /** The seat whose turn it is. */
  active: PlayerId | null
  /** The seat whose spell or ability is on top of the stack. */
  acting: PlayerId | null
  /** The seat shown until now. */
  kept: PlayerId | null
  /** Seats that have lost; the fallback skips them. */
  eliminated: readonly PlayerId[]
}

/** The seats of a table and how they are drawn. */
export interface SeatPlan {
  mode: TableMode
  /** The arrangement of the opponents: `duel` for one opponent in grid mode, `columns` for more, `focus` for the strip. */
  shape: SeatShape
  /** The seat this client plays; drawn last, at the bottom. */
  viewer: PlayerId
  /** Every other seat in turn order, starting after the viewer. */
  opponents: PlayerId[]
  /** The opponent drawn large, in focus mode only. */
  focused: PlayerId | null
  /** Opponents whose battlefield is drawn: all of them in grid mode, only the focused one in focus mode. */
  boards: PlayerId[]
  /** Opponents drawn as compact tiles: all of them in focus mode, none in grid mode. */
  tiles: PlayerId[]
  /** The viewer's teammates in boss mode, drawn beside the viewer at the bottom; none in the other modes. */
  allies: PlayerId[]
  /** Columns for the opponents' boards. */
  columns: 1 | 2 | 3
  /** Whether cards are drawn in the compact variant. */
  compact: boolean
}

/** What `arrangeSeats` needs. */
export interface SeatInput {
  seatCount: number
  viewer: PlayerId
  /** The mode to draw; the default for the seat count when left out. */
  mode?: TableMode
  /** The opponent the player chose to focus; ignored when it is the viewer or not at the table. */
  focus?: PlayerId | null
  context?: FocusContext
  /** The sides of a fight against a boss; boss mode needs them and is the default with them. */
  sides?: BossSides | null
}

const NO_CONTEXT: FocusContext = { active: null, acting: null, kept: null, eliminated: [] }

/** Grid mode for up to `GRID_MAX_SEATS` seats, focus mode for more. */
export function defaultMode(seatCount: number): TableMode {
  return seatCount <= GRID_MAX_SEATS ? 'grid' : 'focus'
}

/** `sides` when the viewer plays against the boss (or is not known); null otherwise, or without a boss. */
export function bossSidesFor(sides: BossSides | null | undefined, viewer?: PlayerId): BossSides | null {
  if (sides === null || sides === undefined || sides.enemies.length === 0) return null
  return viewer !== undefined && sides.enemies.includes(viewer) ? null : sides
}

/** Every seat but `viewer`, in turn order from the seat after it. */
export function opponentsOf(seatCount: number, viewer: PlayerId): PlayerId[] {
  if (seatCount < 2) return []
  return Array.from({ length: seatCount - 1 }, (_, index) => (viewer + 1 + index) % seatCount)
}

/**
 * The opponent to show large when nobody chose one: the active player, else the one whose spell is on top of the stack,
 * else the one shown until now, else the next seat. Who holds priority moves nothing: it goes round the table with every
 * spell, and a board that followed it would be another one for each pass.
 */
export function defaultFocus(
  seatCount: number,
  viewer: PlayerId,
  context: FocusContext = NO_CONTEXT,
): PlayerId | null {
  const opponents = opponentsOf(seatCount, viewer)
  const { active, acting, kept, eliminated } = context
  if (active !== null && opponents.includes(active)) return active
  if (acting !== null && opponents.includes(acting)) return acting
  if (kept !== null && opponents.includes(kept) && !eliminated.includes(kept)) return kept
  return opponents.find((seat) => !eliminated.includes(seat)) ?? opponents[0] ?? null
}

const wholeSeats = (seatCount: number): number =>
  Number.isFinite(seatCount) ? Math.max(0, Math.floor(seatCount)) : 0

/** Arranges the table; total for any input, so a bad seat number never throws. */
export function arrangeSeats(input: SeatInput): SeatPlan {
  const seatCount = wholeSeats(input.seatCount)
  const viewer = seatCount === 0 ? 0 : ((Math.trunc(input.viewer) % seatCount) + seatCount) % seatCount
  const sides = bossSidesFor(input.sides, viewer)
  const asked = input.mode ?? (sides === null ? defaultMode(seatCount) : 'boss')
  // Boss mode needs a boss; without one the table falls back to the rule of the seat count.
  const mode = asked === 'boss' && sides === null ? defaultMode(seatCount) : asked
  const opponents = opponentsOf(seatCount, viewer)
  const compact = seatCount >= COMPACT_FROM_SEATS
  if (mode === 'boss' && sides !== null) {
    const enemies = [sides.boss, ...sides.enemies.filter((seat) => seat !== sides.boss)].filter((seat) =>
      opponents.includes(seat),
    )
    const chosen = input.focus ?? null
    return {
      mode,
      shape: 'boss',
      viewer,
      opponents,
      focused: chosen !== null && enemies.includes(chosen) ? chosen : (enemies[0] ?? null),
      boards: enemies,
      tiles: [],
      allies: opponents.filter((seat) => !enemies.includes(seat)),
      columns: toColumns(enemies.length),
      compact,
    }
  }
  if (mode === 'grid') {
    const columns = Math.min(GRID_MAX_COLUMNS, Math.max(1, opponents.length))
    return {
      mode,
      shape: opponents.length <= 1 ? 'duel' : 'columns',
      viewer,
      opponents,
      focused: null,
      boards: opponents,
      tiles: [],
      allies: [],
      columns: toColumns(columns),
      compact,
    }
  }
  const chosen = input.focus ?? null
  const focused =
    chosen !== null && opponents.includes(chosen) ? chosen : defaultFocus(seatCount, viewer, input.context)
  return {
    mode,
    shape: 'focus',
    viewer,
    opponents,
    focused,
    boards: focused === null ? [] : [focused],
    tiles: opponents,
    allies: [],
    columns: 1,
    compact,
  }
}

function toColumns(columns: number): 1 | 2 | 3 {
  return columns >= 3 ? 3 : columns === 2 ? 2 : 1
}

// ---- Regions of the window ------------------------------------------------------------------------------------

/** The window, in CSS px. */
export interface Viewport {
  width: number
  height: number
}

/** The width classes of the design system: XS under 640, S 640 to 1023, M 1024 to 1279, L 1280 to 1599, XL 1600 up. */
export type Breakpoint = 'xs' | 's' | 'm' | 'l' | 'xl'

/** The smallest window width of each breakpoint. */
export const BREAKPOINT_FROM: Record<Breakpoint, number> = { xs: 0, s: 640, m: 1024, l: 1280, xl: 1600 }

/** The breakpoint of a window width. */
export function breakpointOf(width: number): Breakpoint {
  if (width >= BREAKPOINT_FROM.xl) return 'xl'
  if (width >= BREAKPOINT_FROM.l) return 'l'
  if (width >= BREAKPOINT_FROM.m) return 'm'
  if (width >= BREAKPOINT_FROM.s) return 's'
  return 'xs'
}

/** How the side area (log, chat and stack) is drawn: a column, a rail that opens over the table, or a sheet. */
export type SideKind = 'column' | 'rail' | 'sheet'

const SIDE_OF: Record<Breakpoint, SideKind> = {
  xs: 'sheet',
  s: 'sheet',
  m: 'rail',
  l: 'column',
  xl: 'column',
}

/** A length that follows the window's height: `vh` percent of it between `min` and `max` px (CSS `clamp`). */
export interface HeightClamp {
  min: number
  vh: number
  max: number
}

/** The top bar in px, and on a phone held on its side. */
export const TOP_BAR_PX = 44
export const TOP_BAR_LANDSCAPE_PX = 32
/** The shared strip between the opponents and the own board: one status line, a phone's lower. */
export const STRIP_PX = 36
export const STRIP_PHONE_PX = 28
/** The hand dock; a phone held upright gets the lower one. */
export const HAND_CLAMP: HeightClamp = { min: 104, vh: 16, max: 200 }
export const HAND_PHONE_CLAMP: HeightClamp = { min: 104, vh: 16, max: 140 }
/** A phone's hand dock at its lowest, a peek row: the heads of its cards (name and cost) over the decision bar. */
export const HAND_PEEK_PX = 56
/**
 * What a phone's two boards need at their floor before its hand dock gives way: the opponents' tiles, lands line and
 * a row of cards, and a row of your cards over your pod line (`PHONE_FLOOR_PX` cards).
 */
export const PHONE_BOARDS_PX = 360
/** The hand dock of a seat with nothing to play from it in boss mode: the pass controls beside it need this much, the hand nothing. */
export const HAND_SLIM_PX = 104
/**
 * A hand that one row does not hold grows the dock (not a phone's) to the height of its rows, up to this percent of the
 * window height (`HAND_GROW_VAR`, `handDockNeed`); the boards give up that room.
 */
export const HAND_GROW_VH = 23
/** The custom property of the table's main area that holds the height the hand dock needs for its rows, in px. */
export const HAND_GROW_VAR = '--hand-grow'
/** The own board is this many times as tall as the opponents' area (`minmax(0, 1.15fr)` against `minmax(0, 1fr)`). */
export const OWN_SHARE = 1.15
/** The side column takes this share of the window width between its bounds; M gets a rail of `RAIL_PX`. */
export const SIDE_SHARE = 0.18
export const SIDE_MIN_PX = 272
export const SIDE_MAX_PX = 304
export const RAIL_PX = 44
/** A window lower than this and wider than it is high is a phone on its side. */
export const LANDSCAPE_MAX_HEIGHT = 500
/** The window width from which the step ladder, which also sets the stops, sits in the top bar; below it the stops popover holds it. */
export const LADDER_IN_BAR_MIN_WIDTH_PX = BREAKPOINT_FROM.m

/** The sizes of the table's regions in a window, in px. Rounded nowhere, as CSS is not. */
export interface Regions {
  breakpoint: Breakpoint
  /** A narrow window (XS): the pod strip, the focused board and a lower hand dock. */
  phone: boolean
  /** A phone on its side: the S layout with a lower top bar. */
  landscape: boolean
  side: SideKind
  /** The window has room for the side column (L and up), which the viewer may fold to its rail. */
  foldable: boolean
  /** What the side column or rail takes of the width; 0 for a sheet. */
  sideWidth: number
  /** The area left of the side column. */
  main: Viewport
  topBar: number
  shared: number
  hand: number
  opponents: number
  own: number
  /** In boss mode, how the party's room is split (`splitBoss`); left out elsewhere. */
  party?: PartyRows
  /** The hand dock is the slim bar (`HAND_SLIM_PX`): the seat has nothing to play from it. */
  handSlim?: boolean
  /** A phone: the px the mode's own bars take from the boards (`phoneBarsPx`); 0 when left out. */
  bars?: number
}

/** The boss-mode split's sizes: the allies' row in px, the widest card of the boss's side and of the heroes, the allies' column shares. */
export interface PartyRows {
  band: number
  bossCard: number
  /** The widest card the boss's own board draws in px (`sideFit`). */
  leadCard?: number
  /** The widest card its minions draw in px (`sideFit`); `bossCard` when left out. */
  minionCard?: number
  heroCard: number
  shares: number[]
  /** The widths in px of the boss's side's columns, the boss's first, then each minion's (`sideFit`); `BOSS_SPAN` shares when left out. */
  columns?: number[]
}

const finite = (value: number): number => (Number.isFinite(value) ? Math.max(0, value) : 0)
const clampTo = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value))

/** The px a `HeightClamp` gives in a window of this height. */
export function clampedHeight(range: HeightClamp, height: number): number {
  return clampTo((height * range.vh) / 100, range.min, range.max)
}

/** Sizes the regions of the table for a window, with the side column folded to its rail where `folded`; total for any input. */
export function regionSizes(viewport: Viewport, folded = false, handSlim = false, bars = 0): Regions {
  const width = finite(viewport.width)
  const height = finite(viewport.height)
  const breakpoint = breakpointOf(width)
  const phone = breakpoint === 'xs'
  const landscape = height < LANDSCAPE_MAX_HEIGHT && width > height
  const foldable = SIDE_OF[breakpoint] === 'column'
  const side = foldable && folded ? 'rail' : SIDE_OF[breakpoint]
  const sideWidth =
    side === 'column' ? clampTo(width * SIDE_SHARE, SIDE_MIN_PX, SIDE_MAX_PX) : side === 'rail' ? RAIL_PX : 0
  const topBar = landscape ? TOP_BAR_LANDSCAPE_PX : TOP_BAR_PX
  const shared = phone ? STRIP_PHONE_PX : STRIP_PX
  const slim = handSlim && !phone
  const extra = phone ? finite(bars) : 0
  const hand = slim ? HAND_SLIM_PX : phone ? phoneHandPx(height, extra) : clampedHeight(HAND_CLAMP, height)
  const rest = Math.max(0, height - topBar - shared - hand - (phone ? DECISION_BAR_PX : 0))
  const opponents = rest / (1 + OWN_SHARE)
  const own = rest - opponents
  return {
    breakpoint,
    phone,
    landscape,
    side,
    foldable,
    sideWidth,
    main: { width: width - sideWidth, height },
    topBar,
    shared,
    hand,
    opponents,
    own,
    ...(slim ? { handSlim: true } : {}),
    ...(extra > 0 ? { bars: extra } : {}),
  }
}

/** `range` in CSS, of the window less the `foot` px under the table. */
const clampCss = (range: HeightClamp, foot = 0): string =>
  `clamp(${range.min}px, ${foot > 0 ? `${range.vh / 100} * (100dvh - ${foot}px)` : `${range.vh}dvh`}, ${range.max}px)`

/** The px of a phone's top bar, strip and decision bar: the boards and the hand dock share the rest of the window. */
const phoneFixedPx = (): number => TOP_BAR_PX + STRIP_PHONE_PX + DECISION_BAR_PX

/**
 * A phone's hand dock in a window `height` px high: `HAND_PHONE_CLAMP`, lowered where the window leaves the boards less
 * than `PHONE_BOARDS_PX` besides the `bars` px of the mode's own bars (`phoneBarsPx`), down to the peek row
 * `HAND_PEEK_PX` (`phoneHandCss` writes the same in CSS).
 */
export function phoneHandPx(height: number, bars = 0): number {
  const high = finite(height)
  const spare = high - phoneFixedPx() - PHONE_BOARDS_PX - finite(bars)
  return Math.max(HAND_PEEK_PX, Math.min(spare, clampedHeight(HAND_PHONE_CLAMP, high)))
}

/** The hand dock's top border and its padding (`py-1`): the line of its cards is the dock's height less these. */
const HAND_DOCK_INSET_PX = 9

/** The line a phone's hand cards are laid out for: that of a dock of `HAND_PHONE_CLAMP.min`, where they show whole. */
export const PEEK_ROOM_PX = HAND_PHONE_CLAMP.min - HAND_DOCK_INSET_PX

/** How far a phone's hand cards sink under the dock's bottom edge in a line `room` px high: what a peek row hides. */
export function handSink(room: number, peek: boolean): number {
  return peek ? Math.max(0, Math.round(PEEK_ROOM_PX - finite(room))) : 0
}

/** `phoneHandPx` as a CSS length of the table's height. */
export const phoneHandCss = (bars = 0): string =>
  `clamp(${HAND_PEEK_PX}px, calc(100dvh - ${phoneFixedPx() + PHONE_BOARDS_PX + finite(bars)}px), ${clampCss(HAND_PHONE_CLAMP)})`

/**
 * The `grid-template-rows` of the table's main area: top bar, opponents, shared strip, own board, hand dock. The two
 * board rows share what is left by the weights of `opponents` and `own` (a split, `boardSplit.ts`), else 1 to `OWN_SHARE`.
 * While a choice overlay is open (`choice`) the strip trades places with your board (`CHOICE_AREAS`): the overlay
 * covers both boards and the strip keeps the sentence and the buttons above the hand. `foot` is `TableOptions.foot`.
 */
export function gridRows(
  regions: Pick<Regions, 'phone' | 'landscape'> &
    Partial<Pick<Regions, 'opponents' | 'own' | 'handSlim' | 'bars'>>,
  choice = false,
  foot = 0,
): string {
  const bar = regions.landscape ? TOP_BAR_LANDSCAPE_PX : TOP_BAR_PX
  const hand = regions.phone
    ? phoneHandCss(regions.bars)
    : regions.handSlim === true
      ? `${HAND_SLIM_PX}px`
      : `max(${clampCss(HAND_CLAMP, foot)}, var(${HAND_GROW_VAR}, 0px))`
  const weighted = (regions.opponents ?? 0) > 0 && (regions.own ?? 0) > 0
  const [theirs, own] = weighted ? [weight(regions.opponents), weight(regions.own)] : [1, OWN_SHARE]
  const strip = `${regions.phone ? STRIP_PHONE_PX : STRIP_PX}px`
  const board = `minmax(0, ${own}fr)`
  const rows = `${bar}px minmax(0, ${theirs}fr) ${choice ? `${board} ${strip}` : `${strip} ${board}`} ${hand}`
  return regions.phone ? `${rows} ${DECISION_BAR_PX}px` : rows
}

/** The custom properties a lifted pod column reads its margins from (`podLift`). */
export const POD_LIFT_VARS = { top: '--pod-lift-top', bottom: '--pod-lift-bottom' } as const

/**
 * How far your pod column reaches out of your board's row, in px: the strip starts beside the pod column, so the corner
 * left of it is the pod's. Over the row it takes the strip and the row's padding; while a choice overlay trades the
 * strip and your board (`choice`) the strip lies under the row, and the pod keeps the same place in the window.
 */
export function podLift(choice: boolean): { top: number; bottom: number } {
  return choice ? { top: ZONE_GAP_PX, bottom: STRIP_PX } : { top: STRIP_PX + ZONE_GAP_PX, bottom: 0 }
}

/** A phone's decision bar under the hand, in px: one height in every prompt and between prompts. */
export const DECISION_BAR_PX = 164

/** The table's named areas, top to bottom: bar, opponents, shared strip, your board, the hand beside the controls. */
export const TABLE_AREAS = '"bar bar" "opponents opponents" "shared shared" "own own" "hand controls"'

/** The areas while a choice overlay is open: your board above the strip, so the overlay covers both boards in one piece. */
export const CHOICE_AREAS = '"bar bar" "opponents opponents" "own own" "shared shared" "hand controls"'

/** A phone's areas: the hand across the window and the decision bar (the controls) under it. */
export const PHONE_AREAS =
  '"bar bar" "opponents opponents" "shared shared" "own own" "hand hand" "controls controls"'
export const PHONE_CHOICE_AREAS =
  '"bar bar" "opponents opponents" "own own" "shared shared" "hand hand" "controls controls"'

/** The `grid-template-areas` of the main area for a phone or not, a choice overlay open or not. */
export function tableAreas(phone: boolean, choice: boolean): string {
  if (phone) return choice ? PHONE_CHOICE_AREAS : PHONE_AREAS
  return choice ? CHOICE_AREAS : TABLE_AREAS
}

/** The tallest the hand dock grows for its rows in a window of these regions, in px; 0 on a phone, whose dock keeps its size. */
export function handGrowMost(regions: Pick<Regions, 'phone' | 'main'>): number {
  return regions.phone ? 0 : (regions.main.height * HAND_GROW_VH) / 100
}

const weight = (px: number | undefined): number => Math.round((px ?? 0) * 100) / 100

/** The widest the controls dock gets, in px: the pass buttons in one row with their key hints. */
export const CONTROLS_MAX_PX = 480

/** The controls dock where the hand would not keep its row beside the full dock: its short form, in px. */
export const CONTROLS_SHORT_PX = 288

/**
 * The width of the controls dock in px: one width in every prompt and between prompts, so the hand beside it never
 * moves for a question. The short form where the main area is under `DOCK_FULL_MIN_MAIN_PX`, else as wide as the hand's
 * row leaves up to its widest; 0 on a phone, whose dock is the bar under the hand.
 */
export function controlsWidth(regions: Pick<Regions, 'phone' | 'main'>): number {
  if (regions.phone) return 0
  if (regions.main.width < DOCK_FULL_MIN_MAIN_PX) return CONTROLS_SHORT_PX
  const room = regions.main.width - handRowPx(DOCK_HAND_CARDS, DOCK_HAND_COMMANDERS)
  return Math.floor(Math.min(CONTROLS_MAX_PX, room))
}

/** The `grid-template-columns` of the main area: the hand dock, then the controls dock (`controlsWidth`). */
export function mainColumns(regions: Pick<Regions, 'phone' | 'main'>): string {
  return `minmax(0, 1fr) ${controlsWidth(regions)}px`
}

/** The cards of the hand the controls dock leaves one row for: an opening hand, with a pair of partners to cast beside it. */
const DOCK_HAND_CARDS = 7
const DOCK_HAND_COMMANDERS = 2

/**
 * The narrowest main area in px whose hand dock holds an opening hand and two commanders in one row beside the widest
 * controls dock: the room for the key hints and the whole words of the primary button.
 */
export const DOCK_FULL_MIN_MAIN_PX = handRowPx(DOCK_HAND_CARDS, DOCK_HAND_COMMANDERS) + CONTROLS_MAX_PX

/** How much the controls dock writes in these regions: all of it where the hand keeps its row, less where it would not, the least on a phone. */
export function dockForm(regions: Pick<Regions, 'phone' | 'main'>): DockForm {
  if (regions.phone) return 'compact'
  return regions.main.width >= DOCK_FULL_MIN_MAIN_PX ? 'full' : 'short'
}

/** The `grid-template-columns` of the table: the main area, then the side column or rail. */
export function gridColumns(side: SideKind): string {
  if (side === 'column') {
    return `minmax(0, 1fr) clamp(${SIDE_MIN_PX}px, ${SIDE_SHARE * 100}vw, ${SIDE_MAX_PX}px)`
  }
  return side === 'rail' ? `minmax(0, 1fr) ${RAIL_PX}px` : 'minmax(0, 1fr)'
}

/** The least height a sheet that stops above your board gets from the opponents' area and the shared strip, in px. */
export const SIDE_PANEL_MIN_PX = 280

/** The least height an open rail panel or sheet keeps while a prompt waits in the shared strip, in px: the tabs and a row. */
export const SIDE_DECISION_MIN_PX = 144

/**
 * The `grid-row` of the overlay that holds an open rail panel or sheet, by the lines of the main area's five rows (bar,
 * opponents, shared strip, own board, hand and controls). Never the bar, whose menu stays in reach, and never the
 * hand and controls row, so the hand and the pass control stay pressable. A rail's panel reaches down over your board
 * (your life is in the pod beside it); a sheet stops above your board while the opponents' area and the strip give it
 * `SIDE_PANEL_MIN_PX`, so your life stays in view, and else takes your board as well. While a prompt waits in the strip
 * (`decisionInStrip`) either takes the opponents' row only, which `SidePanelMount` shortens by the prompt sheet's
 * overhang, so the prompt and the cards it asks you to click stay in view and pressable.
 */
export function sidePanelRows(
  regions: Pick<Regions, 'side' | 'opponents' | 'shared'> & Partial<Pick<Regions, 'phone'>>,
  decisionInStrip = false,
): string {
  if (decisionInStrip) return '2 / 3'
  // A phone keeps your board, and the life in its pod line, clear of the sheet: its decision bar holds the answers.
  const aboveOwn =
    regions.side === 'sheet' &&
    (regions.phone === true || regions.opponents + regions.shared >= SIDE_PANEL_MIN_PX)
  return aboveOwn ? '2 / 4' : '2 / 5'
}

// ---- Mode and shape ----------------------------------------------------------------------------------------------

/** Space around the zones of the table and between them, in px. */
export const ZONE_GAP_PX = 8
/** The width of a seat's pod beside its board at its design size: a main area up to that of a 1920x1080 window. */
export const POD_COLUMN_PX = 168
/** The main area a pod column keeps its design size up to: the main area of a 1920x1080 window with its side column. */
export const POD_SCALE_FROM = { width: 1616, height: 1080 } as const
/** The widest pod column, as a multiple of `POD_COLUMN_PX`. */
export const POD_SCALE_MOST = 1.5

/**
 * The width in px of a seat's pod column in a main area: `POD_COLUMN_PX` up to `POD_SCALE_FROM`, then growing with
 * the smaller of the area's width and height in steps of 4 px, up to `POD_SCALE_MOST` times, so the pod keeps its
 * size beside the cards of a large screen (224 px at 2560x1440).
 */
export function podColumnPx(main: { width: number; height: number }): number {
  const grown = Math.min(
    finite(main.width) / POD_SCALE_FROM.width,
    finite(main.height) / POD_SCALE_FROM.height,
  )
  const scale = Math.min(POD_SCALE_MOST, Math.max(1, grown))
  return Math.floor((POD_COLUMN_PX * scale) / 4) * 4
}

/** How many times its design size a pod column of this main area is drawn (`podColumnPx`): the zoom of its pod. */
export function podScale(main: { width: number; height: number }): number {
  return podColumnPx(main) / POD_COLUMN_PX
}
/** A board column narrower than this is not drawn: the table switches to focus mode. */
export const MIN_COLUMN_PX = 280

/** The width of the narrowest board grid mode would draw for `seatCount` seats in a main area `mainWidth` wide. */
export function gridColumnWidth(seatCount: number, mainWidth: number): number {
  const opponents = Math.max(1, wholeSeats(seatCount) - 1)
  const inner = finite(mainWidth) - 2 * ZONE_GAP_PX
  // One opponent: a wide board beside the pod column. More: equal columns of one-line pods.
  if (opponents === 1) return inner - POD_COLUMN_PX - ZONE_GAP_PX
  const columns = Math.min(GRID_MAX_COLUMNS, opponents)
  return (inner - (columns - 1) * ZONE_GAP_PX) / columns
}

/** What `chooseMode` needs. */
export interface ModeInput {
  seatCount: number
  /** The width of the main area, from `regionSizes`. */
  mainWidth: number
  /** The mode the player chose from the menu, which wins over the rule. */
  override?: TableMode | undefined
  /** The sides of a fight against a boss, which opens in boss mode. */
  sides?: BossSides | null | undefined
  viewer?: PlayerId | undefined
}

/**
 * Boss mode in a fight against a boss; else grid for 2 to 4 seats, focus for 5 or more or when a grid column would
 * be under `MIN_COLUMN_PX`; the player may override.
 */
export function chooseMode({ seatCount, mainWidth, override, sides, viewer }: ModeInput): TableMode {
  if (override !== undefined) return override
  if (bossSidesFor(sides, viewer) !== null) return 'boss'
  if (defaultMode(wholeSeats(seatCount)) === 'focus') return 'focus'
  return gridColumnWidth(seatCount, mainWidth) < MIN_COLUMN_PX ? 'focus' : 'grid'
}

/** Where a seat's pod goes: beside its board as a column, above it as one line, or nowhere (a tile already says it). */
export type PodPlace = 'aside' | 'line' | 'none'

/** What `planTable` needs. */
export interface TableInput extends Omit<SeatInput, 'mode'> {
  viewport: Viewport
  /** The mode the player chose, if any. */
  mode?: TableMode | undefined
  /** The seat whose turn it is; in focus mode its tile leads the strip. */
  active?: PlayerId | null | undefined
  /** The viewer folded the side column to its rail (`sideFold.ts`). */
  sideFolded?: boolean | undefined
  /** The seat has nothing to play from its hand dock: in boss mode the dock is a slim bar (`HAND_SLIM_PX`). */
  handSlim?: boolean | undefined
}

/** `tiles` with `active` moved to the front, the rest as they were; unchanged when `active` is not among them. */
export function activeFirst(tiles: readonly PlayerId[], active: PlayerId | null | undefined): PlayerId[] {
  if (active === null || active === undefined || !tiles.includes(active)) return [...tiles]
  return [active, ...tiles.filter((seat) => seat !== active)]
}

/**
 * Boss mode on a phone: with minions, every seat of the boss's side is a tile and only the focused one (the boss
 * unless a tile was picked) has its board drawn; the boss alone is drawn whole.
 */
export function bossOnPhone(plan: SeatPlan, phone: boolean): SeatPlan {
  if (!phone || plan.shape !== 'boss' || plan.boards.length <= 1) return plan
  const focused = plan.focused ?? plan.boards[0] ?? null
  return { ...plan, tiles: plan.boards, boards: focused === null ? [] : [focused], columns: 1 }
}

/**
 * The height in px of the party's band over your board in boss mode: a row of boards, at most `ALLIES_OWN_MOST` of
 * your row so your board stays the larger; a tile strip on a phone or where that share is under `ALLIES_MIN_PX`.
 */
export function alliesBandPx(
  regions: Pick<Regions, 'phone' | 'opponents' | 'own'> & { main?: Pick<Viewport, 'height'> },
  allies: number,
): number {
  if (allies <= 0) return 0
  if (regions.phone) return regions.main === undefined ? ALLY_STRIP_PX : tileStripPx(regions.main.height)
  const room = finite(regions.opponents) + finite(regions.own)
  const most = Math.floor(finite(regions.own) * ALLIES_OWN_MOST)
  if (most < ALLIES_MIN_PX) return ALLY_STRIP_PX
  return Math.round(Math.min(ALLIES_MAX_PX, most, Math.max(ALLIES_MIN_PX, room * ALLIES_SHARE)))
}

/** The row of the boss's abilities over its side (`h-8`). */
export const BOSS_ABILITIES_PX = 32

/** The boss's board is this many shares of its side's width, beside one share per minion. */
export const BOSS_SPAN = 2

/** A hero's board widened in the party's row takes this many shares of it, beside one share per other hero. */
export const ALLY_WIDE_SPAN = 3

/** The party's tile strip on a phone (`h-14`). */
export const ALLY_STRIP_PX = 56
/** A strip of one-line tiles (name and life) on a short phone: the party's and the boss's side's (`TileStrip` `line`, `h-8`). */
export const TILE_LINE_PX = 32
/** A phone lower than this draws boss mode's tile strips and the boss's pod on one line each, the details a tap away. */
export const SHORT_PHONE_PX = 760

/** Whether a phone window `height` px high is short: its mode's bars keep to one line (`SHORT_PHONE_PX`). */
export const shortPhone = (height: number): boolean => finite(height) < SHORT_PHONE_PX

/** The height in px of a boss mode tile strip on a phone window `height` px high. */
export const tileStripPx = (height: number): number => (shortPhone(height) ? TILE_LINE_PX : ALLY_STRIP_PX)

/** The gap under each bar of boss mode's sides (`gap-1` on a short phone, else `gap-2`). */
export const bossGapPx = (phone: boolean, height: number): number =>
  phone && shortPhone(height) ? SHORT_GAP_PX : ZONE_GAP_PX
const SHORT_GAP_PX = 4

/** Where the opponents' battlefields begin on a phone, under their tile and lands line: the head `PHONE_BOARDS_PX` holds. */
export const PHONE_HEAD_PX = 112
/** The boss's framed pod line on a phone over its battlefield: its name row on a short phone, else a row of figures too. */
const bossPodPx = (short: boolean): number => (short ? 4 + TILE_LINE_PX : 8 + 58)
/** The focused board's zones line under the boss side's tiles where a phone is not short. */
const ZONES_LINE_PX = 32

/**
 * The px a phone's mode spends on bars of its own besides the two board rows that `PHONE_BOARDS_PX` holds: in boss
 * mode the party's strip with its gap, and what the boss's side spends over its battlefield (its abilities, its pod
 * line or its tiles) beyond the opponents' head `PHONE_HEAD_PX`; 0 elsewhere.
 */
export function phoneBarsPx(seats: Pick<SeatPlan, 'shape' | 'allies' | 'tiles'>, height: number): number {
  if (seats.shape !== 'boss') return 0
  const gap = bossGapPx(true, height)
  const short = shortPhone(height)
  const party = seats.allies.length === 0 ? 0 : tileStripPx(height) + gap
  const side =
    seats.tiles.length > 0 ? tileStripPx(height) + gap + (short ? 0 : ZONES_LINE_PX) : bossPodPx(short) + gap
  return Math.max(0, BOSS_ABILITIES_PX + gap + side - PHONE_HEAD_PX) + party
}

/** The share of the boards' room the party's row of boards takes, and its bounds in px. */
export const ALLIES_SHARE = 0.34
export const ALLIES_MIN_PX = 120
export const ALLIES_MAX_PX = 280
/** The most of your row the party's row of boards takes. */
export const ALLIES_OWN_MOST = 0.45

/** The whole layout of the table for a window and a seat count. */
export interface TablePlan {
  regions: Regions
  seats: SeatPlan
  /** Your own pod: a column beside your board, or a line over it on a narrow window. */
  pod: PodPlace
  /** The pod of the opponent whose board is drawn large: as yours, but none on a phone, where the tile above the board has the figures. */
  opponentPod: PodPlace
  /** Whether the step ladder (the stop buttons) sits in the top bar; otherwise it is in the dock's "Stops" popover. */
  ladderInBar: boolean
  /** How much the controls dock writes (`dockForm`). */
  dock: DockForm
}

/** Sizes the regions, chooses the mode and arranges the seats. */
export function planTable(input: TableInput): TablePlan {
  const sized = regionSizes(input.viewport, input.sideFolded === true)
  const seatCount = wholeSeats(input.seatCount)
  const mode = chooseMode({
    seatCount,
    mainWidth: sized.main.width,
    override: input.mode,
    sides: input.sides,
    viewer: input.viewer,
  })
  const arranged = bossOnPhone(arrangeSeats({ ...input, seatCount, mode }), sized.phone)
  // A seat with nothing in its hand dock gives the boards that room, in boss mode only; a phone's hand dock gives the
  // mode's own bars theirs.
  const slim = input.handSlim === true && arranged.shape === 'boss'
  const bars = sized.phone ? phoneBarsPx(arranged, sized.main.height) : 0
  const regions =
    slim || bars > 0 ? regionSizes(input.viewport, input.sideFolded === true, slim, bars) : sized
  // The strip leads with the seat whose turn it is, so that it is in view where the strip scrolls and one place to look at everywhere.
  const seats = { ...arranged, tiles: activeFirst(arranged.tiles, input.active) }
  const pod: PodPlace = regions.phone ? 'line' : 'aside'
  const tiled = seats.shape === 'focus' || (seats.shape === 'boss' && seats.tiles.length > 0)
  return {
    regions,
    seats,
    pod,
    opponentPod: regions.phone && tiled ? 'none' : pod,
    ladderInBar: BREAKPOINT_FROM[regions.breakpoint] >= LADDER_IN_BAR_MIN_WIDTH_PX,
    dock: dockForm(regions),
  }
}
