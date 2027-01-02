/**
 * The centre overlay a card prompt lays its cards out in: a panel over both boards, with the shared strip under it
 * keeping the sentence and the buttons. A phone uses it for every choice of cards, so a prompt never scrolls inside its
 * sheet, and any window for a long list (more than `FILTER_FROM` cards), whose cards would otherwise scroll sideways in
 * a thin row. The panel is sized to its cards (`overlayLayout.ts`) from the room the table measures here.
 */
import { createContext, useContext, useLayoutEffect } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { POD_COLUMN_PX, ZONE_GAP_PX } from '../layout'
import type { Viewport } from '../layout'
import { FILTER_FROM } from './cardsText'
import type { OverlayRoom } from './overlayLayout'
import { useDecisionHome } from './useDecisionHome'

/** The overlay's element as the window of a list whose home has no room for it, held open while `on`; null otherwise. */
export function useWindowHost(on: boolean): HTMLElement | null {
  const overlay = useContext(ChoiceOverlayContext)
  const host = on && overlay !== null ? overlay.host : null
  const claim = overlay?.claim
  const used = host !== null
  useLayoutEffect(() => (used && claim !== undefined ? claim() : undefined), [used, claim])
  return host
}

/** What a card prompt reads to lay its cards out in the overlay. */
export interface ChoiceOverlay {
  /** The element the cards are drawn into; null before it mounts. */
  host: HTMLElement | null
  /** The table is a phone's. */
  phone: boolean
  /**
   * Every choice of cards takes the overlay: a phone, and any table without a side column, whose decision sheet lies
   * over the hand and is folded while a prompt's cards are on show.
   */
  every: boolean
  /** The room inside the overlay's element: measured, or worked out from the window before it has a size. */
  room: OverlayRoom
  /** What the controls dock takes of the overlay (`dockInset`). */
  inset: DockInset
  /** Opens the overlay while the caller holds it; the function returned lets it go. */
  claim: () => () => void
  /** The overlay is open. */
  open: boolean
  /** The opening-hand decision floats in the overlay (every table off a phone), with the seats' keep status in it. */
  opening: boolean
  /** The ref of the overlay's element (`ChoiceHost` in `TableGrid`). */
  attach: (element: HTMLElement | null) => void
}

/** The table's overlay; none outside a table, where a prompt keeps its cards in place. */
export const ChoiceOverlayContext = createContext<ChoiceOverlay | null>(null)

/** What the overlay means to the parts of the table that lie under it: it changes far less often than the overlay. */
export interface OverlayPlace {
  /** The table is a phone's. */
  phone: boolean
  /** The opening-hand decision floats in the overlay. */
  floats: boolean
  /** The overlay is open where the opening hand floats in it. */
  floating: boolean
}

/** Held by the table beside `ChoiceOverlayContext`, for what a measured room or a phone's open window must not redraw. */
export const OverlayPlaceContext = createContext<OverlayPlace>({
  phone: false,
  floats: false,
  floating: false,
})

/** The room before the element has a size (a test, a hidden box): most of the window's width, over half its height. */
export function guessRoom(viewport: Viewport, phone: boolean): OverlayRoom {
  return phone
    ? { width: viewport.width - 16, height: viewport.height * 0.5, phone }
    : { width: viewport.width * 0.78, height: viewport.height * 0.55, phone }
}

/** The room inside `box`, padding left out, in steps of 8 px so a pixel of change does not lay the cards out again. */
export function roomOf(box: HTMLElement): { width: number; height: number } | null {
  const style = getComputedStyle(box)
  const across = (a: string, b: string): number => (parseFloat(a) || 0) + (parseFloat(b) || 0)
  const width = box.clientWidth - across(style.paddingLeft, style.paddingRight)
  const height = box.clientHeight - across(style.paddingTop, style.paddingBottom)
  if (!(width > 0 && height > 0)) return null
  return { width: Math.floor(width / 8) * 8, height: Math.floor(height / 8) * 8 }
}

/** The least width a window of cards keeps beside the dock: two players' cards and the button over them. */
const BESIDE_DOCK_LEAST_PX = 400

/** The least height a window of cards keeps over the dock: a name, a row of cards and the top of the next. */
const OVER_DOCK_LEAST_PX = 180

/** What the window of cards leaves free at two of its edges, in px. */
export interface DockInset {
  right: number
  bottom: number
}

/** The dock takes nothing. */
export const NO_INSET: DockInset = { right: 0, bottom: 0 }

/** The sides of a box on the page. */
type Sides = Pick<DOMRect, 'left' | 'right' | 'top' | 'bottom'>

/**
 * What the window leaves free for a controls dock that stands in the corner and has grown over the strip into the
 * window, as it does in a low window: the little height it covers where a row of cards still stands over it, else its
 * width. A dock as wide as the table leaves nothing beside it, so the window keeps its whole width there.
 */
export function dockInset(host: Sides, dock: Sides): DockInset {
  if (dock.top >= host.bottom || dock.left - host.left < BESIDE_DOCK_LEAST_PX) return NO_INSET
  if (dock.top - host.top >= OVER_DOCK_LEAST_PX)
    return { right: 0, bottom: Math.ceil(host.bottom - dock.top) }
  return { right: Math.max(0, Math.ceil(host.right - dock.left)), bottom: 0 }
}

/** How far your pod column at its design width reaches into the table from its left edge: the board's padding, the column and its gap. */
export const OWN_POD_REACH_PX = 8 + POD_COLUMN_PX + ZONE_GAP_PX
/**
 * The least width of the opening panel's room for a row of seven of the least cards (`OPENING_CARD_LEAST_PX`) with the
 * panel's padding: under it the room leaves out no pod column.
 */
export const OPENING_ROOM_LEAST_PX = 600

/**
 * Where the opening-hand panel stands off a phone: over the whole table between the top bar and the hand dock, kept
 * clear of your pod column (and so of your life) by the same margin on both sides, so it stays centred. Where that
 * margin would leave the room under `OPENING_ROOM_LEAST_PX` (a narrow tablet), it stands over the opponents and the
 * strip only, full width, and your board and pod stay clear below it. `column` is the pod column's width (`podColumnPx`).
 */
export function openingPlace(mainWidth: number, column = POD_COLUMN_PX): { rows: string; inset: number } {
  const inset = OWN_POD_REACH_PX - POD_COLUMN_PX + column
  return mainWidth - 2 * inset >= OPENING_ROOM_LEAST_PX
    ? { rows: '2 / 5', inset }
    : { rows: '2 / 4', inset: 0 }
}

/** Whether a choice among `count` cards takes the overlay: every choice where `every` (a phone, a table without a side column), a long list anywhere. */
export function wantsOverlay(count: number, every: boolean): boolean {
  return every ? count > 0 : count > FILTER_FROM
}

/** The overlay's element for a choice among `count` cards, held open while the caller is mounted; null to draw in place. */
export function useChoiceOverlay(count: number): HTMLElement | null {
  const overlay = useContext(ChoiceOverlayContext)
  // Cards are laid out under the question only where the Stack panel is the home; any other home opens the window.
  const { home } = useDecisionHome()
  const every = overlay?.every === true || (home !== null && home !== 'panel')
  const host = overlay !== null && wantsOverlay(count, every) ? overlay.host : null
  const claim = overlay?.claim
  const used = host !== null
  useLayoutEffect(() => (used && claim !== undefined ? claim() : undefined), [used, claim])
  return host
}

/** The overlay's element for the opening-hand decision where the table floats it (`ChoiceOverlay.opening`), held open while the caller is mounted; null to draw in the strip. */
export function useOpeningOverlay(): HTMLElement | null {
  const overlay = useContext(ChoiceOverlayContext)
  const host = overlay !== null && overlay.opening ? overlay.host : null
  const claim = overlay?.claim
  const used = host !== null
  useLayoutEffect(() => (used && claim !== undefined ? claim() : undefined), [used, claim])
  return host
}

/**
 * Whether the opening-hand decision is open in the overlay, so the strip and the hand dock leave out what the overlay
 * carries. Another choice in the overlay (a long list of targets) leaves the hand drawn.
 */
export function useOpeningInOverlay(): boolean {
  const { floating } = useContext(OverlayPlaceContext)
  const mulligan = usePlay((state) => {
    const kind = state.pending?.decision.kind
    return typeof kind === 'object' && kind !== null && 'Mulligan' in kind
  })
  return floating && mulligan
}

/** The room the open overlay has; a table's guess outside one. */
export function useOverlayRoom(): OverlayRoom {
  return useContext(ChoiceOverlayContext)?.room ?? { width: 960, height: 480, phone: false }
}
