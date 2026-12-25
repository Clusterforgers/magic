/** Pure sizes of a seat's pod panel: its rows by the height of its column, and how large the pictures of its commanders, graveyard and exile are drawn in the room they leave. */
import { POD_COLUMN_PX } from './layout'

/** The space between the pictures of a corner in px. */
export const CORNER_GAP_PX = 4
/** The smallest picture a corner draws, the width of the smallest card the fit engine draws; under it the corner keeps its chips. */
export const CORNER_MIN_PX = 44
/** The padding of a pod panel (`p-2`) and the gap between its blocks (`gap-2`) in px. */
export const POD_PAD_PX = 8
export const POD_GAP_PX = 8
/** The gap between the blocks of a snug or cramped pod (`gap-1.5`) in px: its rows stand closer. */
export const POD_GAP_CLOSE_PX = 6
/** The seat's coloured top edge of a pod panel (`SEAT_EDGE`, `border-t-2`) in px. */
export const POD_EDGE_PX = 2
/** The width inside a pod panel in px: the pictures of a corner lie in it. */
export const CORNER_ROOM_PX = POD_COLUMN_PX - 2 * POD_PAD_PX
/** The widest picture a corner draws: two of them fill the pod's width. */
export const CORNER_MAX_PX = Math.floor((CORNER_ROOM_PX - CORNER_GAP_PX) / 2)
/** The px a second partner adds to its slot: its head shows above the one over it. */
export const PARTNER_HEAD_PX = 16

/** A card is this many times as high as wide. */
const ASPECT = 7 / 5

/** What `planCorner` needs. */
export interface CornerInput {
  /** The pictures to draw: the commanders' slot, the graveyard and the exile count one each. */
  slots: number
  /** The width inside the pod in px. */
  width: number
  /** The height left for the corner in px; null while the pod is not measured. */
  height: number | null
  /** The px the tallest slot grows by: a partner pair's second head. */
  extra?: number
}

/** The row of pictures: how many stand in it and their box in px. */
export interface CornerPlan {
  columns: number
  width: number
  height: number
}

const whole = (value: number): number => (Number.isFinite(value) ? Math.max(0, Math.floor(value)) : 0)

/** The height of a picture `width` px wide, in whole px. */
export function pictureHeight(width: number): number {
  return Math.round(whole(width) * ASPECT)
}

/**
 * The pictures of a corner in one row: the widest that fits the room across and up, at most `CORNER_MAX_PX`. Null
 * where even the least picture does not fit, so the corner keeps its chips. With no height measured (a test, a hidden
 * zone) the least picture is drawn.
 */
export function planCorner(input: CornerInput): CornerPlan | null {
  const slots = whole(input.slots)
  if (slots === 0) return null
  const across = Math.floor((whole(input.width) - (slots - 1) * CORNER_GAP_PX) / slots)
  const up =
    input.height === null
      ? CORNER_MIN_PX
      : Math.floor((whole(input.height) - whole(input.extra ?? 0)) / ASPECT)
  const width = Math.min(CORNER_MAX_PX, across, up)
  return width >= CORNER_MIN_PX ? { columns: slots, width, height: pictureHeight(width) } : null
}

/** The heights in px of a pod panel's fixed rows: none of them wraps, so the pod's height follows from its tier alone. */
export const POD_ROW = {
  /** The name row. */
  name: 24,
  /** The life figure's row. */
  life: 40,
  /** The untapped sources' line of the mana block. */
  sources: 20,
  /** The pool's line of the mana block. */
  pool: 24,
  /** A row of chips that scrolls sideways; `lineCoarse` under a coarse pointer, whose chips are 32 px high. */
  line: 28,
  lineCoarse: 36,
} as const

/**
 * The least pod column that draws the corner's least picture: the name row, the life row, one row of chips and a
 * picture `CORNER_MIN_PX` wide, with the gaps, the panel's edge and padding (196 px); the split's floor for it.
 */
export const POD_PICTURES_PX = 200

/**
 * The least pod column of a snug pod, whose mana reads on two lines without scrolling: the name row, the life row, the
 * sources' line, the pool's row and a picture `CORNER_MIN_PX` wide, with its closer gaps, the edge and padding; the
 * split's floor for your own pod.
 */
export const POD_SNUG_PX = 210

/**
 * The least pod column of a snug pod that keeps a row for its chips under the pictures (off a finger): the rows of
 * `POD_SNUG_PX` with the pool's line at its own height, a gap and the chips' row; boss mode's floor for your pod.
 */
export const POD_CHIPS_ROW_PX = 240

/** The least pod column the split leaves: it holds a cramped pod, whose zones are a row of chips (156 px). */
export const POD_CRAMPED_PX = 160

/** What a cramped pod needs under a finger, whose rows of chips are 8 px higher, in px. */
export const POD_CRAMPED_COARSE_PX = 172

/** The least column of a slim pod that has a row for its mana and chips under its zones, in px; `coarse` under a finger. */
export const POD_SLIM_ROWS_PX = { fine: 94, coarse: 110 } as const

/**
 * How a pod panel lays its rows out: `roomy` keeps the mana block (sources over pool) above the pictures and the
 * chips under them; `snug` keeps the block, so the mana reads without scrolling, and its chips follow the pool on its
 * line, in closer gaps, or keep their row under the pictures where the column holds it (`PodPlan.chipsRow`); `tight` folds mana and chips into one row; `cramped` also draws the zones as chips; `slim` (a phone on its
 * side) stands the life beside the name over one line with the count of every zone, which opens them all in a list.
 */
export type PodTier = 'roomy' | 'snug' | 'tight' | 'cramped' | 'slim'

/** The widest picture of a pod that is not roomy: its rows come before its pictures. */
export const CORNER_SNUG_PX = 48

/** The px a pod keeps for its note (a mulligan, a loss, a boss's phases) while it shows one. */
export const POD_NOTE_PX = 56

/** What `planPod` needs: all of it comes from the column and the game, none from what the pod's rows hold. */
export interface PodInput {
  /** The height of the pod's column in px; null while it is not measured. */
  height: number | null
  /** The pictures of the corner (`CornerInput.slots`) and the px a partner pair adds (`CornerInput.extra`). */
  slots: number
  extra?: number
  /** The main pointer is a finger: a row of chips is 8 px higher. */
  coarse?: boolean
  /** The pod shows a note, which takes `POD_NOTE_PX` of the column. */
  note?: boolean
}

/** The rows of a pod and the pictures of its corner; `corner` is null where the corner is chips. */
export interface PodPlan {
  tier: PodTier
  corner: CornerPlan | null
  /** The chips have a row of their own under the pictures: a roomy pod, and a snug one from `POD_CHIPS_ROW_PX`; a slim one has a row for its mana and chips. */
  chipsRow: boolean
}

/** The room of a `tier` pod's corner in a column of `height` px: the column less the pod's fixed rows, gaps, edge and padding. */
export function cornerRoom(
  height: number,
  tier: Exclude<PodTier, 'cramped' | 'slim'>,
  coarse = false,
): number {
  const line = coarse ? POD_ROW.lineCoarse : POD_ROW.line
  const gap = tier === 'snug' ? POD_GAP_CLOSE_PX : POD_GAP_PX
  const head = POD_EDGE_PX + 2 * POD_PAD_PX + POD_ROW.name + gap + POD_ROW.life + gap
  const rows =
    tier === 'roomy'
      ? POD_ROW.sources + POD_ROW.pool + POD_GAP_PX + line
      : tier === 'snug'
        ? POD_ROW.sources + line
        : line
  return Math.max(0, whole(height) - head - rows - gap)
}

/**
 * The rows and pictures of a pod panel from the height of its column alone, so nothing the pod's rows hold (mana,
 * chips, clocks) and no card size of the board resizes or moves a picture: the roomiest rows that leave the least
 * picture its height. Only a roomy pod draws pictures wider than `CORNER_SNUG_PX`, so a step between tiers changes a
 * picture by 4 px at most. A column that is not measured is roomy with the least pictures.
 */
export function planPod(input: PodInput): PodPlan {
  const { slots, extra = 0, coarse = false, note = false } = input
  if (input.height === null) {
    return {
      tier: 'roomy',
      corner: planCorner({ slots, width: CORNER_ROOM_PX, height: null, extra }),
      chipsRow: true,
    }
  }
  const capped = (found: CornerPlan): CornerPlan => {
    const width = Math.min(found.width, CORNER_SNUG_PX)
    return { columns: found.columns, width, height: pictureHeight(width) }
  }
  const height = Math.max(0, input.height - (note ? POD_NOTE_PX + POD_GAP_PX : 0))
  for (const tier of ['roomy', 'snug', 'tight'] as const) {
    if (tier === 'snug') {
      // The chips' row under the pictures where the column holds it: the pool's line is then the pool's alone.
      const line = coarse ? POD_ROW.lineCoarse : POD_ROW.line
      const room = cornerRoom(height, 'snug', coarse) + line - POD_ROW.pool - POD_GAP_CLOSE_PX - line
      const rowed = planCorner({ slots, width: CORNER_ROOM_PX, height: room, extra })
      if (rowed !== null) return { tier, corner: capped(rowed), chipsRow: true }
    }
    const found = planCorner({
      slots,
      width: CORNER_ROOM_PX,
      height: cornerRoom(height, tier, coarse),
      extra,
    })
    if (found === null) continue
    return { tier, corner: tier === 'roomy' ? found : capped(found), chipsRow: tier === 'roomy' }
  }
  if (height < (coarse ? POD_CRAMPED_COARSE_PX : POD_CRAMPED_PX - 4)) {
    const rows = height >= (coarse ? POD_SLIM_ROWS_PX.coarse : POD_SLIM_ROWS_PX.fine)
    return { tier: 'slim', corner: null, chipsRow: rows }
  }
  return { tier: 'cramped', corner: null, chipsRow: false }
}

/**
 * What the corner of a seat draws, for `planPod`: a slot each for the graveyard and the exile and one for the command
 * zone (its cards, or its outline in a Commander game) unless the commanders wait in the viewer's hand dock, and the
 * px a partner pair's second head adds.
 */
export function cornerSlots(
  commanders: number,
  inDock: boolean,
  commandSlot: boolean,
): { slots: number; extra: number } {
  const drawn = inDock ? 0 : commanders
  return {
    slots: (drawn > 0 || (!inDock && commandSlot) ? 1 : 0) + 2,
    extra: Math.max(0, drawn - 1) * PARTNER_HEAD_PX,
  }
}
