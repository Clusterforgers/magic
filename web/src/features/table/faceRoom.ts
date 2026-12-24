/**
 * The room a card has for its marks, in px (pure): the height of what a text face draws beside them, which of it gives
 * way so that they stand whole, and the rows that marks take. The box of a card shrinks with its zone and the type never
 * does, so a small face cannot hold everything; a card in play tells its state before its type and cost.
 */

/** The height of a row of marks: a mark of 16 px and the gap under it. */
export const MARK_ROW_PX = 18
/** The gap between two marks, across and down. */
export const MARK_GAP_PX = 2

/** A mark in its row: how wide it is, and how many rows high where its words take two lines. */
export interface MarkBox {
  px: number
  lines?: number
}

/** Marks laid into rows `span` px wide, each filled as far as it goes and as high as its highest mark: how many rows, and the px left in the last. */
export function flowOf(marks: readonly MarkBox[], span: number): { rows: number; left: number } {
  let rows = 0
  let high = 0
  let left = span
  for (const { px, lines = 1 } of marks) {
    if (high > 0 && px + MARK_GAP_PX <= left) {
      left -= px + MARK_GAP_PX
      high = Math.max(high, lines)
    } else {
      rows += high
      high = lines
      left = span - px
    }
  }
  return { rows: rows + high, left }
}

/** The rows that `marks` take in a slot `span` px wide. */
export const rowsOf = (marks: readonly MarkBox[], span: number): number => flowOf(marks, span).rows

// The share of a picture's height that the marks at its foot may take.
const FOOT_SHARE = 0.4

/** The rows of marks at the foot of a picture `height` px high, one at least. */
export function footRows(height: number): number {
  return Math.max(1, Math.floor((height * FOOT_SHARE + MARK_GAP_PX) / MARK_ROW_PX))
}

// The borders of a face, the padding over its name, the margins and padding of the slot, less the gap under the last row.
const FRAME_PX = 8
// The slot of a low face has no margin nor padding at its top and foot.
const LOW_FRAME_PX = 4
const LINE_PX = 15
const COST_PX = 18
// The line height of the name (`leading-tight`) and of the number at the foot (`leading-snug`) by their text size.
const NAME_LINE = 1.25
const STAT_LINE = 1.375

/** What a text face draws beside its marks. */
export interface FaceWants {
  /** The height of the face. */
  height: number
  /** The text size of its name and its number. */
  namePx: number
  /** How many lines its name takes. */
  nameLines: number
  /** How many lines its mana cost takes, 0 for none. */
  costLines: number
  /** The cost is still to be paid (a card in a hand), so it stays. */
  pays: boolean
  /** It draws a type line. */
  type: boolean
  /** It draws a line of keywords. */
  keywords: boolean
  /** The height of its foot without the number, which `stat` adds. */
  foot: number
  stat: boolean
  /** A face on its side too low for the margins of the slot (`LOW_FACE_PX`). */
  low: boolean
  /** The rows its marks take, and the fewest that hold the least of each. */
  rows: number
  least: number
}

/** The lines of each part a face draws, and the rows of marks that fit whole beside them. */
export interface FaceRoom {
  name: number
  type: 0 | 1 | 2
  keywords: 0 | 1 | 2
  cost: boolean
  rows: number
}

type Step = Omit<FaceRoom, 'name' | 'rows'>

// From the whole face to its marks alone: what a player needs least in play goes first.
const STEPS: readonly Step[] = [
  { type: 1, keywords: 1, cost: true },
  { type: 0, keywords: 1, cost: true },
  { type: 0, keywords: 1, cost: false },
  { type: 0, keywords: 0, cost: false },
]
const WHOLE: Step = { type: 2, keywords: 2, cost: true }

/**
 * The parts that fit beside the marks. A face without marks leaves out only what it would cut; else the second lines go first, then the type, the
 * cost and the keywords, each only while the marks have too few rows. The name is worth more than fuller marks, so its
 * second line goes only where they would not even stand in their fewest rows.
 */
export function faceRoom(wants: FaceWants): FaceRoom {
  const spare = (name: number, { type, keywords, cost }: Step): number =>
    wants.height -
    (wants.low ? LOW_FRAME_PX : FRAME_PX) -
    wants.foot -
    (wants.stat ? wants.namePx * STAT_LINE : 0) -
    name * wants.namePx * NAME_LINE -
    LINE_PX * ((wants.type ? type : 0) + (wants.keywords ? keywords : 0)) -
    COST_PX * (cost || wants.pays ? wants.costLines : 0)
  const free = (name: number, step: Step): number => Math.max(0, Math.floor(spare(name, step) / MARK_ROW_PX))
  const face = (name: number, step: Step): FaceRoom => ({
    ...step,
    cost: step.cost || wants.pays,
    name,
    rows: free(name, step),
  })
  const { nameLines } = wants
  const fits = (step: Step): boolean =>
    wants.rows === 0 ? spare(nameLines, step) >= -MARK_GAP_PX : free(nameLines, step) >= wants.rows
  const found = [WHOLE, ...STEPS].find(fits)
  if (found !== undefined) return face(nameLines, found)
  const least = STEPS[STEPS.length - 1] ?? WHOLE
  return face(free(nameLines, least) >= wants.least ? nameLines : 1, least)
}

/** A face on its side is low: up to this height it has a row of marks only without the margins of its slot, else none. */
export const LOW_FACE_PX = 72
/** A face on its side lower than this has no line of its own for its number, which lies over its corner. */
export const LOWEST_FACE_PX = 40
/** A face on its side lower than this has no room for a sign beside its number; lying down says that it is tapped. */
export const LEAST_SIGN_PX = 31

/** How wide the power and toughness box over a picture is. */
export function statWidth(text: string): number {
  return Math.ceil(text.length * 7.5 + 14)
}
