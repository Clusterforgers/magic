/** What a text face leaves out to draw its marks whole (pure): a card in play tells its state before its type and cost. */

/** The height in px of one line of a mark with the gap under it. */
export const MARK_ROW_PX = 18
const LINE_PX = 15
const COST_PX = 18
// The borders, the padding over the name and the margins of the art slot, less the gap the last row of marks does not need.
const FRAME_PX = 8
// The number at the foot, or the foot of a card without one.
const FOOT_PX = { stat: 18, none: 4 }

/** A face and what it wants to draw. */
export interface FaceWants {
  /** The height of the face in px. */
  height: number
  /** How many lines its name takes. */
  nameLines: number
  /** It draws a mana cost. */
  cost: boolean
  /** It has a number at its foot. */
  stat: boolean
  /** It has a line of keywords. */
  keywords: boolean
  /** The rows its marks take. */
  rows: number
}

/** The lines of each part a face draws. */
export interface FaceRoom {
  type: 0 | 1 | 2
  keywords: 0 | 1 | 2
  cost: boolean
}

// From the whole face to its marks alone: what a player needs least in play goes first.
const STEPS: readonly FaceRoom[] = [
  { type: 2, keywords: 2, cost: true },
  { type: 1, keywords: 1, cost: true },
  { type: 0, keywords: 1, cost: true },
  { type: 0, keywords: 1, cost: false },
  { type: 0, keywords: 0, cost: false },
]

/** The parts that fit beside `rows` rows of marks, and the rows there are then. A face without marks is whole. */
export function faceRoom(wants: FaceWants): FaceRoom & { rows: number } {
  const free = ({ type, keywords, cost }: FaceRoom): number =>
    Math.floor(
      (wants.height -
        FRAME_PX -
        (wants.stat ? FOOT_PX.stat : FOOT_PX.none) -
        LINE_PX * (wants.nameLines + type + (wants.keywords ? keywords : 0)) -
        (wants.cost && cost ? COST_PX : 0)) /
        MARK_ROW_PX,
    )
  const [whole, ...less] = STEPS as [FaceRoom, ...FaceRoom[]]
  if (wants.rows === 0) return { ...whole, rows: Math.max(0, free(whole)) }
  const least = less.at(-1) ?? whole
  const found = STEPS.find((step) => free(step) >= wants.rows) ?? least
  return { ...found, rows: Math.max(1, free(found)) }
}
