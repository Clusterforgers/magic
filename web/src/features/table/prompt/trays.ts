/** The trays of a scry, a surveil, an order and piles: how large their cards stand in the room of the window, and the words of their answers. */
import type { OverlayRoom } from './overlayLayout'
import { countOf } from './combatText'

/** What the frame of the window takes, both sides together, in px. */
const FRAME_PX = 28
/** What the question and the answers take under the trays off a phone, in px. */
const FOOT_PX = 128
/** The same in a room under `LOW_PX` high, where the chip is left out (`window-foot`), in px. */
const LOW_FOOT_PX = 80
const LOW_PX = 300
/** What View table takes over the trays on a phone, in px. */
const HEAD_PX = 52
/** The gap between cards and between trays, in px. */
const GAP_PX = 8
/** The padding and border of a tray, both sides together, in px. */
const TRAY_PAD_PX = 14
/** The name of a tray with its gap, in px. */
const NAME_PX = 24
/** The line of place numbers over the cards, and the row of buttons under them, in px. */
const PLACE_PX = 18
const MOVES_PX = 32
/** A card is five wide to seven high. */
const CARD_RATIO = 7 / 5
/** The widest and the narrowest a card is drawn, in px. */
const MOST = { desk: 168, phone: 132 } as const
const LEAST = { desk: 72, phone: 60 } as const
/** The widest a card that is asked about alone is drawn, in px. */
const ALONE_PX = 224

/** How the trays stand. */
export interface TrayLayout {
  /** The width of a card, in px. */
  card: number
  /** The trays stand one under the other, each as wide as all the cards; else side by side, sharing one row. */
  stacked: boolean
  /** The width of the trays together, in px: the same however the cards are split, so nothing moves but the cards. */
  width: number
}

/** What stands beside the pictures in a tray. */
export interface TrayExtras {
  /** The cards carry their place in the tray. */
  places?: boolean
  /** A row of buttons stands under the cards. */
  moves?: boolean
}

/** The room for the trays in the window, in px. */
function inner(room: OverlayRoom): { width: number; height: number } {
  return room.phone
    ? { width: room.width - FRAME_PX, height: room.height - FRAME_PX - HEAD_PX }
    : {
        width: room.width * 0.92 - FRAME_PX,
        height: room.height * 0.94 - FRAME_PX - (room.height < LOW_PX ? LOW_FOOT_PX : FOOT_PX),
      }
}

/**
 * The layout of `count` cards in `trays` trays: side by side with one place to spare, or one under the other, whichever
 * draws the cards larger; side by side where both are the same.
 */
export function trayLayout(
  room: OverlayRoom,
  count: number,
  trays: number,
  extras: TrayExtras = {},
): TrayLayout {
  const { width, height } = inner(room)
  const beside = NAME_PX + TRAY_PAD_PX + (extras.places ? PLACE_PX : 0) + (extras.moves ? MOVES_PX : 0)
  const size = room.phone ? 'phone' : 'desk'
  const drawn = (across: number, high: number): number =>
    Math.floor(Math.max(LEAST[size], Math.min(MOST[size], across, (high - beside) / CARD_RATIO)))
  const cards = Math.max(1, count)
  const slots = Math.max(cards + 1, trays)
  const rowPad = trays * TRAY_PAD_PX + (slots - 1) * GAP_PX
  const row = drawn((width - rowPad) / slots, height)
  const columnPad = TRAY_PAD_PX + (cards - 1) * GAP_PX
  const column = drawn((width - columnPad) / cards, (height - (trays - 1) * GAP_PX) / trays)
  // A phone is narrow: where both draw the least card, a tray of the whole width wraps into fewer rows.
  const stacked = room.phone ? column >= row : column > row
  const wide = stacked ? cards * column + columnPad : slots * row + rowPad
  return { card: stacked ? column : row, stacked, width: Math.floor(Math.min(width, wide)) }
}

/** The width a tray needs for `count` cards in one row, and for one place while it is empty, in px. */
export function trayPx(count: number, card: number): number {
  const slots = Math.max(1, count)
  return TRAY_PAD_PX + slots * card + (slots - 1) * GAP_PX
}

/** The width of a card that is asked about alone, in px. */
export function aloneCardPx(room: OverlayRoom): number {
  const { width, height } = inner(room)
  return Math.floor(Math.max(LEAST.phone, Math.min(ALONE_PX, width * 0.7, height / CARD_RATIO)))
}

/**
 * What Confirm does to a split: `away` cards of `total` go to `place` ("on the bottom", "in the graveyard"), the rest
 * stay on top.
 */
export function splitWords(away: number, total: number, place: string): string {
  if (away === 0) return total === 1 ? 'Keep it on top' : `Keep all ${total} on top`
  return away === total ? `Put all ${total} ${place}` : `Put ${away} ${place}`
}

/** What a screen reader hears of a tray: "On top: 2 cards". */
export function trayWords(name: string, count: number): string {
  return `${name}: ${count === 0 ? 'no cards' : countOf(count, 'card')}`
}
