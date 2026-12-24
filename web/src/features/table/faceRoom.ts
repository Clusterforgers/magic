/**
 * The room a text face has for its marks. The box of a card shrinks with its zone and the type never does, so the name,
 * the cost, the type line and the stat box can leave the marks a sliver; the lines that say least give way first.
 */

/** The height of one row of marks in px: a chip in words or a glyph. */
export const MARK_ROW_PX = 17

// The face's border and the padding over the name less the gap under the last row, then the margins and padding of the slot the marks lie in.
const EDGE_PX = 5
const SLOT_PX = 8
const TEXT_LINE_PX = 15
const COST_PX = 18
const STAT_PX = 17
/** The most lines a type line or a keyword line takes. */
const MOST_LINES = 2

/** The most rows of marks the other lines make room for. */
const MOST_ROWS = 2

/** What a face draws beside its marks. */
export interface FaceParts {
  /** The height of the face in px. */
  height: number
  /** How many lines its mana cost takes: 0 for none. */
  cost: number
  /** Whether it draws a line of keywords. */
  keywords: boolean
  /** How many rows its marks would take: 0 for none. */
  marks: number
}

/** The lines each part of a face may take. */
export interface FaceLines {
  name: number
  type: number
  keywords: number
  /** How many rows of marks fit whole under those lines. */
  rows: number
}

/**
 * The lines of a standing face that draws every part: as many as there are where it has no mark, else the most that
 * leave the marks their rows, `MOST_ROWS` of them at most. Keywords give way first (the preview has them), then the type line, then a second line of
 * the name.
 */
export function faceLines({ height, cost, keywords, marks }: FaceParts): FaceLines {
  const wanted = keywords ? MOST_LINES : 0
  const steps: [number, number, number][] = [
    [MOST_LINES, MOST_LINES, wanted],
    [MOST_LINES, 1, Math.min(1, wanted)],
    [MOST_LINES, 1, 0],
    [MOST_LINES, 0, 0],
    [1, 0, 0],
  ]
  const rowsOf = ([name, type, words]: [number, number, number]): number => {
    const taken = EDGE_PX + SLOT_PX + STAT_PX + cost * COST_PX + (name + type + words) * TEXT_LINE_PX
    return Math.max(0, Math.floor((height - taken) / MARK_ROW_PX))
  }
  const first = steps[0] as [number, number, number]
  // The whole name is worth more than a second row, so its second line goes only for the first one.
  const last = steps[steps.length - 1] ?? first
  const named = steps.slice(0, -1)
  const wants = Math.min(marks, MOST_ROWS, Math.max(1, ...named.map(rowsOf)))
  const kept = marks === 0 ? first : (named.find((step) => rowsOf(step) >= wants) ?? last)
  return { name: kept[0], type: kept[1], keywords: kept[2], rows: rowsOf(kept) }
}

/**
 * A face on its side is low: up to this height its marks stand beside the stat box as signs, since the row over it
 * would be cut.
 */
export const LOW_FACE_PX = 72

/** A face on its side lower than this has no room for a sign beside its name; lying down says that it is tapped. */
export const LEAST_SIGN_PX = 31

// A digit or a letter of the 12 px marks, and the padding of a mark.
const CHAR_PX = 6.4
const MARK_PADDING_PX = 8

/** How wide (px) a mark of the 12 px text writes `text`, never less than it is. */
export function markWidth(text: string): number {
  return Math.ceil(text.length * CHAR_PX + MARK_PADDING_PX)
}

/** How wide (px) the power and toughness box over a picture is. */
export function statWidth(text: string): number {
  return Math.ceil(text.length * 7.5 + 14)
}

// The gap between two marks, across and down.
const GAP_PX = 4

/**
 * How many rows marks in these words take in a slot `width` px wide: a mark that does not fit starts a new row, and one
 * wider than the slot breaks onto a second line.
 */
export function wordRows(words: readonly string[], width: number): number {
  let rows = words.length > 0 ? 1 : 0
  let used = 0
  for (const word of words) {
    const whole = markWidth(word)
    const wide = Math.min(whole, width)
    if (used > 0 && used + GAP_PX + wide > width) {
      rows += 1
      used = 0
    }
    used += (used > 0 ? GAP_PX : 0) + wide
    if (whole > width) rows += 1
  }
  return rows
}
