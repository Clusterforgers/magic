/** The boards of boss mode as `splitBoss` reads them: their widths in the table's frames and what each row spends besides lanes. */
import { allyShares, holdBoss, minionOneRow, OWN_POD_PX, POD_MIN_PX, sideFit, sideShares } from './bossSplit'
import type { BossBoard, BossSplit, BossSplitInput } from './bossSplit'
import type { LaneCounts } from './laneFit'
import type { PlayerId } from '@/protocol/generated'
import { BOSS_ABILITIES_PX, BOSS_SPAN, ZONE_GAP_PX, podColumnPx, podScale } from './layout'
import type { Regions, SeatPlan } from './layout'

/** The padding of a battlefield's zone and the border and padding of a seat frame, one side, in px (`p-1`, `border-2 p-1`). */
const ZONE_PAD_PX = 4
const FRAME_PX = 6
/** The border and padding of a hero's frame in the party's row, one side (`border-2 p-0.5`): thin, so two heroes side by side keep a band of cards more. */
export const ALLY_FRAME_PX = 4
/** The tile of an ally over its board (`h-14`), its zone chips beside it, and the gap under it (`gap-1`). */
const ALLY_TILE_PX = 56 + 4
/** A minion's pod line over its board, and the gap under it. */
const MINION_HEAD_PX = 40 + ZONE_GAP_PX
/** What a seat frame of the boss's side takes besides its lanes: its border and padding and its board's padding, both sides. */
const SIDE_FRAME_PX = 2 * FRAME_PX + 2 * ZONE_PAD_PX

/** What the boss-mode split reads of the table: the counts of every board and whether your hand has a card to play. */
export interface BossCounts {
  /** Your board. */
  own: LaneCounts
  /** The boss's board first, then each minion's. */
  theirs: readonly LaneCounts[]
  /** The other heroes' boards, in the party's order. */
  allies: readonly LaneCounts[]
  /** Your hand has a card, a commander or a top card to play. */
  ownReady: boolean
}

/** The split of the room of `regions` for the boss-mode boards, with the chrome of the boss's row (for the sheet's room). */
export function bossSplitOf(
  regions: Regions,
  seats: SeatPlan,
  counts: BossCounts,
  reserve: number,
  overhang: number,
  held: BossSplit | null = null,
): { split: BossSplit; shares: number[]; columns: number[]; chrome: number; lead: number; card: number } {
  const main = regions.main.width
  const inner = main - 2 * ZONE_GAP_PX
  const minions = Math.max(0, seats.boards.length - 1)
  const room = inner - minions * ZONE_GAP_PX
  // The side's lanes are shared by what each board shows (`sideShares`); the boss's column adds its pod beside them.
  const frame = SIDE_FRAME_PX
  const column = podColumnPx(regions.main)
  const scale = podScale(regions.main)
  const pod = minions === 0 ? 0 : column + ZONE_GAP_PX
  const sideWeights = sideShares(counts.theirs.slice(0, 1 + minions))
  const weight = sideWeights.reduce((a, b) => a + b, 0)
  const lanes = Math.max(0, room - pod - (1 + minions) * frame)
  const given =
    minions === 0
      ? [inner]
      : sideWeights.map((each, at) => (lanes * each) / weight + frame + (at === 0 ? pod : 0))
  const boss: BossBoard[] = counts.theirs.map((each, at) =>
    at === 0
      ? { width: (given[0] ?? inner) - frame - column - ZONE_GAP_PX, counts: each }
      : { width: (given[at] ?? 0) - frame, counts: each, head: MINION_HEAD_PX },
  )
  const shares = allyShares(counts.allies)
  const allyGaps = Math.max(0, counts.allies.length - 1) * ZONE_GAP_PX
  const sum = shares.reduce((a, b) => a + b, 0)
  const allies: BossBoard[] = counts.allies.map((each, at) => ({
    width: ((inner - allyGaps) * (shares[at] ?? 0)) / Math.max(1, sum) - 2 * ALLY_FRAME_PX - 2 * ZONE_PAD_PX,
    counts: each,
  }))
  const bossChrome =
    2 * ZONE_GAP_PX + BOSS_ABILITIES_PX + ZONE_GAP_PX + 2 * FRAME_PX + 2 * ZONE_PAD_PX + reserve
  const sheet = Math.ceil(Math.max(0, overhang) / 8) * 8
  const own: BossBoard = {
    width: main - 2 * ZONE_GAP_PX - column - ZONE_GAP_PX - 2 * ZONE_PAD_PX,
    counts: counts.own,
  }
  const input: BossSplitInput = {
    room: regions.opponents + regions.own,
    boss,
    bossChrome,
    bossFloor: bossChrome - 2 * ZONE_PAD_PX + Math.ceil(POD_MIN_PX * scale) + sheet - reserve,
    allies,
    allyChrome: 2 * ALLY_FRAME_PX + ALLY_TILE_PX + 2 * ZONE_PAD_PX,
    own,
    ownChrome: 2 * ZONE_GAP_PX + 2 * ZONE_PAD_PX,
    ownReady: counts.ownReady,
    ownFloor: 2 * ZONE_GAP_PX + Math.ceil(OWN_POD_PX * scale),
    gap: ZONE_GAP_PX,
  }
  const split = holdBoss(input, held)
  // The boss's board widens over its share where its card needs it (`sideFit`); the minions take the rest.
  const side = sideFit(input, split)
  const columns = minions === 0 ? given : side.widths.map((each, at) => each + frame + (at === 0 ? pod : 0))
  return { split, shares, columns, chrome: bossChrome, lead: side.lead, card: side.card }
}
/** Whether the minion in a column `column` px wide (`sideColumns`' widths) draws its pod as two lines (`minionOneRow`); false without a width. */
export function minionColumnOneRow(column: number | undefined): boolean {
  return column !== undefined && Number.isFinite(column) && minionOneRow(column - SIDE_FRAME_PX)
}

/**
 * The grid columns of the boss's side: the boss's board and each minion still playing at its width of `widths` (the
 * split's, indexed like `boards`) as a share of the row, or `BOSS_SPAN` shares beside one per minion without them.
 */
export function sideColumns(
  boards: readonly PlayerId[],
  playing: readonly PlayerId[],
  widths: readonly number[] | undefined,
): string {
  if (playing.length === 0) return 'minmax(0, 1fr)'
  const shares = [boards[0], ...playing].map((seat) => {
    const width = seat === undefined ? undefined : widths?.[boards.indexOf(seat)]
    return width !== undefined && Number.isFinite(width) && width > 0 ? width : null
  })
  if (shares.some((share) => share === null)) {
    return `minmax(0, ${BOSS_SPAN}fr) repeat(${playing.length}, minmax(0, 1fr))`
  }
  return shares.map((share) => `minmax(0, ${Math.round(share ?? 1)}fr)`).join(' ')
}
