/** Pure sizes of a seat's pod column: which of its parts it draws, and on how many lines, by the height of the column alone. */

/** The padding of a pod panel (`p-2`) in px. */
export const POD_PAD_PX = 8
/** The gap between the parts of a pod panel (`gap-1`) in px. */
export const POD_GAP_PX = 4
/** The seat's coloured top edge of a pod panel (`SEAT_EDGE`, `border-t-2`) in px. */
export const POD_EDGE_PX = 2

/** The heights in px of a pod panel's parts, for a mouse and for a finger: none of them follows from what it holds. */
export const POD_ROW = {
  /** The name, on two lines of small type where it is long. */
  name: { fine: 26, coarse: 26 },
  /** The life figure beside the hand, the library and the clocks. */
  life: { fine: 40, coarse: 40 },
  /** The mana, or one of its two lines. */
  mana: { fine: 24, coarse: 24 },
  /** Another seat's commanders. */
  commander: { fine: 20, coarse: 32 },
  /** The counts of the graveyard and the exile. */
  piles: { fine: 28, coarse: 36 },
  /** A line of the marks and the gap over it. */
  marks: { fine: 28, coarse: 36 },
} as const

/** The height in px of a card in the list of the piles. */
export const PILE_LINE_PX = { fine: 20, coarse: 44 } as const

/** The least pod column of a desktop's opponents, whose pod keeps a line of marks and a few cards of its piles. */
export const POD_PICTURES_PX = 200

/** The least pod column of your own seat; the split's floor for it. */
export const POD_SNUG_PX = 210

/** The least pod column the split leaves: the pod's fixed parts, its marks sharing the mana's line. */
export const POD_CRAMPED_PX = 160

/** What that pod needs under a finger, in px. */
export const POD_CRAMPED_COARSE_PX = 172

/** The least column of a slim pod that has a row for its mana and chips under its zones, in px; `coarse` under a finger. */
export const POD_SLIM_ROWS_PX = { fine: 94, coarse: 110 } as const

/**
 * The least column of a slim pod whose zones have a row under the name (`h-6`, `h-7`, its edge, gap and `p-1`), in px. A
 * lower one keeps the name's row alone, and one figure beside the life opens every zone.
 */
export const POD_SLIM_PX = { fine: 64, coarse: 72 } as const

/** The px a pod keeps for its note (a mulligan, a loss, a boss's phases) while it shows one. */
export const POD_NOTE_PX = 56

/** The room in px from which a pod without a list has the line of names: with 10 px of its gaps and its foot it is 18 px high. */
export const POD_NAMES_PX = 10

/** From this much room for the piles and marks (px) the mana has two lines, and from the second another seat's commanders a line. */
export const POD_ROOMY_PX = { mana: 128, commander: 72 } as const

/**
 * How a pod panel is laid out: `full` draws every part, name, life, mana, commanders, piles and marks, down the whole
 * column; `slim` (a boss's side, a phone on its side) stands the life beside the name over one line with the count of
 * every zone, which opens them all in a list.
 */
export type PodTier = 'full' | 'slim'

/** What `planPod` needs: the column and the game, and for the marks alone how many cards the list over them has. */
export interface PodInput {
  /** The height of the pod's column in px; null while it is not measured. */
  height: number | null
  /** The pod names its commanders: another seat's in a Commander game. */
  commander?: boolean
  /** The main pointer is a finger. */
  coarse?: boolean
  /** The cards in the graveyard and the exile: the marks may stand where the list of a few cards leaves room. */
  cards?: number
  /** The pod shows a note, which takes `POD_NOTE_PX` of the column. */
  note?: boolean
}

/** The parts of a pod in its column. */
export interface PodPlan {
  tier: PodTier
  /** The sources and the pool have a line each; else they share one. */
  manaLines: 1 | 2
  /** The commanders have a line of their own; else they are a count beside the piles. */
  commander: boolean
  /** The most lines the marks take at the foot of the pod; 0 where they follow the mana on its line. */
  marks: number
  /** The cards that matter are listed under the counts of the piles. */
  list: boolean
  /** Without room for the list, one line names the cards that can be used from the piles; the parts then stand closer. */
  names: boolean
  /** A slim pod has a row for its mana and chips. */
  chipsRow: boolean
  /** A slim pod is one row: its zones stand behind one figure beside the life. */
  oneRow: boolean
}

const whole = (value: number): number => (Number.isFinite(value) ? Math.max(0, Math.floor(value)) : 0)

/**
 * The parts of a pod panel from the height of its column alone, so nothing the pod says (mana, marks, cards) moves
 * another part of it. What the fixed parts leave goes to the list of the piles, and up to half of it, or what a
 * list of few cards leaves, to the marks as they come. With less room first the mana folds to one line, then the commanders to a count, then the marks
 * onto the mana's line. A column that is not measured has every part.
 */
export function planPod(input: PodInput): PodPlan {
  const { commander = false, coarse = false, note = false, cards = Infinity } = input
  if (input.height === null)
    return {
      tier: 'full',
      manaLines: 2,
      commander,
      marks: 4,
      list: true,
      names: false,
      chipsRow: false,
      oneRow: false,
    }
  const by = coarse ? 'coarse' : 'fine'
  const height = whole(input.height - (note ? POD_NOTE_PX + POD_GAP_PX : 0))
  if (height < (coarse ? POD_CRAMPED_COARSE_PX : POD_CRAMPED_PX - 4)) {
    const chipsRow = height >= POD_SLIM_ROWS_PX[by]
    const oneRow = height < POD_SLIM_PX[by]
    return {
      tier: 'slim',
      manaLines: 1,
      commander: false,
      marks: 0,
      list: false,
      names: false,
      chipsRow,
      oneRow,
    }
  }
  const { name, life, mana, piles } = POD_ROW
  const least = [name, life, mana, piles].reduce((sum, row) => sum + row[by] + POD_GAP_PX, -POD_GAP_PX)
  const room = height - POD_EDGE_PX - 2 * POD_PAD_PX - least
  const named = POD_ROW.commander[by] + POD_GAP_PX
  const twoLines = room - mana[by] - (commander ? named : 0) >= POD_ROOMY_PX.mana
  const lined = commander && room - named >= POD_ROOMY_PX.commander
  const body = room - (twoLines ? mana[by] : 0) - (lined ? named : 0)
  const line = POD_ROW.marks[by]
  return {
    tier: 'full',
    manaLines: twoLines ? 2 : 1,
    commander: lined,
    marks:
      body < line ? 0 : Math.max(1, Math.floor(Math.max(body * 0.5, body - cards * PILE_LINE_PX[by]) / line)),
    list: body >= line,
    names: body < line && body >= POD_NAMES_PX,
    chipsRow: false,
    oneRow: false,
  }
}
