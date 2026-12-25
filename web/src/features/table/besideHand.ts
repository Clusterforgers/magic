/**
 * The cards of a graveyard or of exile that stand beside your hand while you can cast, play or use them from there
 * (flashback, embalm, an adventure on its way), as MTG Arena shows them. They take the dock's free edge only: a hand that needs the room
 * keeps it, and the zone's chip lists the cards as ever.
 */
import type { ObjectId, ObjectView, PriorityOptions } from '@/protocol/generated'
import { offered } from './handReason'
import { COMMAND_GAP_PX, HAND_FLOOR_PX, HAND_GAP_PX } from './handFit'
import type { DockLayouts, HandLayout } from './handFit'

/** The zones whose usable cards stand beside the hand. */
export type BesideZone = 'graveyard' | 'exile'

/** The graveyard or exile `object` lies in; undefined for a card anywhere else. */
export function besideZone(object: ObjectView | undefined): BesideZone | undefined {
  const zone = object?.zone
  if (zone === 'Exile') return 'exile'
  return typeof zone === 'object' && 'Graveyard' in zone ? 'graveyard' : undefined
}

/** The cards that stood beside the hand in turn `turn`. */
export interface Beside {
  turn: number
  ids: readonly ObjectId[]
  /** The zone each of them lay in, in the order of `ids`. */
  zones: readonly BesideZone[]
}

/** No card beside the hand. */
export const NONE_BESIDE: Beside = { turn: -1, ids: [], zones: [] }

/**
 * The cards beside the hand now: those already there this turn that still lie in the zone they stood there for, then
 * those `options` lets the holder cast, play or use. A card stays for its turn, so nothing comes and goes with each
 * question, but one that was cast and went on to exile is gone; `held` itself comes back when nothing changed.
 */
export function besideNow(
  held: Beside,
  turn: number,
  options: PriorityOptions | undefined,
  objects: Readonly<Record<ObjectId, ObjectView>>,
): Beside {
  const kept =
    held.turn === turn ? held.ids.filter((id, at) => besideZone(objects[id]) === held.zones[at]) : []
  const usable =
    options === undefined
      ? []
      : [...offered(options), ...(options.abilities ?? []).map((ability) => ability.object)]
  const cards = [...new Set([...kept, ...usable])].flatMap((id) => {
    const zone = besideZone(objects[id])
    return zone === undefined ? [] : [{ id, zone }]
  })
  const same =
    held.turn === turn &&
    cards.length === held.ids.length &&
    cards.every(({ id, zone }, at) => id === held.ids[at] && zone === held.zones[at])
  return same || (cards.length === 0 && held.ids.length === 0)
    ? held
    : { turn, ids: cards.map(({ id }) => id), zones: cards.map(({ zone }) => zone) }
}

/** The least room between the cards beside the hand and the hand, in px. */
const APART_PX = 8

/** The width of "Your hand is empty." in px. */
const EMPTY_PX = 150

/**
 * How many of `count` cards stand at the left edge of a line of `width` px, each as large as a card of the hand, without
 * the hand (`hand` cards with `commanders` at its head, in the middle of the line) giving up any room; and their layout.
 */
export function besideRoom(
  layouts: DockLayouts,
  { width, hand, commanders, count }: { width: number; hand: number; commanders: number; count: number },
): { shown: number; layout: HandLayout } {
  const { box, gap, perRow, scrolls } = layouts.hand
  const head =
    commanders === 0 ? 0 : (layouts.commandWidth ?? commanders * (box.width + HAND_GAP_PX) + COMMAND_GAP_PX)
  const row = hand === 0 ? EMPTY_PX : perRow * box.width + (perRow - 1) * gap
  const free = scrolls ? 0 : (width - head - row) / 2 - APART_PX
  const wide = Math.max(HAND_FLOOR_PX, Math.min(box.width, Math.floor(free)))
  const shown = Math.max(0, Math.min(count, Math.floor((free + HAND_GAP_PX) / (wide + HAND_GAP_PX))))
  const height = Math.round((box.height / box.width) * wide)
  const layout = {
    ...layouts.hand,
    box: { width: wide, height },
    gap: HAND_GAP_PX,
    rows: 1,
    perRow: shown,
    overlap: 0,
  }
  return { shown, layout: { ...layout, scrolls: false } }
}

/** The spoken name of the cards beside the hand: "Your cards to play from the graveyard and exile". */
export const BESIDE_LABEL = 'Cards you can use from the graveyard and exile'
