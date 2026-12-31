// Goal: the boss-mode split shares the table's height by what each board draws: the rows add up to the room, a board with more permanents gets more, the boss's side stays under its cap and its cards under the heroes' (the boss's own board at 60 % of your card or more where its minions hold the side at the floor), the boss's side without permanents keeps the room of its first ones, an ally's or an idle own board without permanents is one line, a hand that will fill an empty board keeps your row, your pod column is held whole where the room allows, and a room too small for boards leaves the allies a strip of tiles, one line high where your board would lose its band of cards; the boss's side starts its lanes from shares by what each shows and widens the boss's board for its card, its minions whole in the rest, your card held as large as beside allies at their share; the hand dock of a seat with nothing to play is a slim bar in boss mode only.
import { describe, expect, it } from 'vitest'
import {
  ALLY_LINE_PX,
  ALLY_MIN_SHARE,
  ALLY_ROW_MIN_PX,
  ALLY_SHARE,
  BOSS_FAIR_SHARE,
  BOSS_SCALE,
  BOSS_SIDE_MOST,
  MINION_GAP_PX,
  MINION_LINE_PX,
  MINION_ROWS_PX,
  minionOneRow,
  OWN_BAND_PX,
  OWN_LINE_PX,
  OWN_POD_PX,
  allyLeast,
  allyShares,
  sideShares,
  holdBoss,
  sideFit,
  permanentsIn,
  splitBoss,
} from './bossSplit'
import type { BossBoard, BossSplitInput } from './bossSplit'
import { LANE_LIMITS, fitLanes, ladderOf, laneHeight } from './laneFit'
import { rungAtMost } from './holdFit'
import type { LaneCounts } from './laneFit'
import { must } from '@/test-utils/batches'
import { ALLY_FRAME_PX, bossSplitOf, minionColumnOneRow, sideColumns } from './bossRows'
import { fixtureState, withBoss } from './dev/devGame'
import { buildFixture } from './dev/fixture'
import { seatCounts } from './boardSplit'
import { bossSidesOf } from './selectors'
import {
  ALLY_STRIP_PX,
  BOSS_SPAN,
  HAND_SLIM_PX,
  POD_COLUMN_PX,
  TILE_LINE_PX,
  ZONE_GAP_PX,
  gridRows,
  planTable,
  regionSizes,
} from './layout'
import type { BossSides } from './layout'

const board = (width: number, counts: LaneCounts, head?: number): BossBoard =>
  head === undefined ? { width, counts } : { width, counts, head }

/** About `n` permanents: 40 % lands, 35 % creatures, the rest others, as a mid-game board is. */
function permanents(n: number): LaneCounts {
  const lands = Math.round(n * 0.4)
  const creatures = Math.round(n * 0.35)
  return { lands, creatures, other: Math.max(0, n - lands - creatures) }
}

const NONE: LaneCounts = { lands: 0, creatures: 0, other: 0 }

interface Shape {
  room?: number
  boss?: number
  allies?: number[]
  own?: number
  ready?: boolean
  minions?: number[]
}

/** The input of a window about 1130 px wide: the boss's board 560 wide, allies and your board by the share of the row. */
function input({
  room = 650,
  boss = 15,
  allies = [10, 10],
  own = 10,
  ready = true,
  minions = [],
}: Shape = {}): BossSplitInput {
  const shares = allyShares(allies.map(permanents))
  const sum = shares.reduce((a, b) => a + b, 0)
  return {
    room,
    boss: [board(560, permanents(boss)), ...minions.map((count) => board(260, permanents(count), 48))],
    bossChrome: 76,
    bossFloor: 196,
    allies: allies.map((count, at) =>
      board(((1112 - 8 * allies.length) * (shares[at] ?? 1)) / sum - 20, permanents(count)),
    ),
    allyChrome: 80,
    own: board(930, permanents(own)),
    ownChrome: 24,
    ownReady: ready,
    ownFloor: 136,
    gap: 8,
  }
}

describe('splitBoss', () => {
  it.each([480, 560, 650, 800, 1100, 1500])('the rows add up to a room of %i px', (room) => {
    for (const allies of [[], [10], [10, 3], [4, 4, 12]]) {
      const split = splitBoss(input({ room, allies }))
      expect(split.opponents + split.own).toBeCloseTo(room, 5)
      expect(split.band).toBeLessThanOrEqual(split.own)
      expect(split.opponents).toBeLessThanOrEqual(room * BOSS_SIDE_MOST + 1e-6)
      if (allies.length === 0) expect(split.band).toBe(0)
    }
  })

  it.each([
    // [boss permanents, minions, room]
    [15, [], 650],
    [40, [], 650],
    [60, [12, 12], 900],
    [20, [], 1100],
  ] as const)('caps the boss side: %i permanents, minions %j, room %i', (boss, minions, room) => {
    const split = splitBoss(input({ room, boss, minions: [...minions] }))
    expect(split.opponents).toBeLessThanOrEqual(room * BOSS_SIDE_MOST + 1e-6)
    // Its cards are never larger than the heroes'.
    expect(split.bossCard).toBeLessThanOrEqual(Math.floor(split.heroCard * BOSS_SCALE))
    expect(split.bossCard).toBeLessThanOrEqual(split.heroCard)
  })

  it('gives a board with more permanents more room', () => {
    const few = splitBoss(input({ allies: [4, 4] }))
    const many = splitBoss(input({ allies: [14, 14] }))
    expect(many.band).toBeGreaterThan(few.band)
    const lean = splitBoss(input({ own: 4, allies: [14, 14] }))
    const crowded = splitBoss(input({ own: 24, allies: [14, 14] }))
    expect(crowded.own - crowded.band).toBeGreaterThan(lean.own - lean.band)
  })

  it.each([
    [[10, 10], 690],
    [[10], 650],
  ])(
    "draws the allies %j at 100 px cards or more in a room of %i px beside a Spirit's line",
    (allies, room) => {
      const given = input({ room, allies, own: 0, ready: false })
      const split = splitBoss(given)
      const most = Math.max(...given.allies.map((ally) => laneHeight(ally.width, ally.counts, 100)))
      expect(split.band).toBeGreaterThanOrEqual(given.allyChrome + most)
      expect(split.band).toBeGreaterThanOrEqual(ALLY_ROW_MIN_PX)
    },
  )

  it.each([
    // [room, allies]
    [480, []],
    [650, []],
    [650, [0]],
    [800, [0, 0]],
    [1100, [0, 0, 0]],
    [1500, []],
  ])(
    "keeps the boss's empty side the room of its first permanents in a room of %i px beside allies %j",
    (room, allies) => {
      const bare = splitBoss(input({ room, boss: 0, allies, own: 0, ready: true }))
      const first = splitBoss(input({ room, boss: 1, allies, own: 0, ready: true }))
      // A minimum share of the table from the start, under its cap and never more than the party's.
      expect(bare.opponents).toBeGreaterThanOrEqual(Math.min(room * BOSS_SIDE_MOST, 196))
      expect(bare.opponents).toBeLessThanOrEqual(bare.own)
      // Its first permanent moves no row.
      expect(first.opponents).toBeCloseTo(bare.opponents, 5)
    },
  )

  it("takes one line for an ally's or an idle own board without permanents and gives the rest to the boards that draw some", () => {
    const bare = splitBoss(input({ boss: 0, allies: [0, 0], own: 0, ready: false }))
    expect(bare.band).toBe(ALLY_LINE_PX)
    expect(bare.own - bare.band - 8).toBeGreaterThanOrEqual(OWN_LINE_PX)
    // A Spirit's empty row is a line; the ally that plays takes the room instead.
    const spirit = splitBoss(input({ own: 0, ready: false }))
    expect(spirit.own - spirit.band - 8).toBe(OWN_LINE_PX)
    const alone = splitBoss(input({ own: 0, ready: false, allies: [12] }))
    expect(alone.band).toBeGreaterThan(splitBoss(input({ own: 12, allies: [12] })).band)
  })

  it('keeps room for your board while your hand can still fill it', () => {
    const waiting = splitBoss(input({ own: 0, ready: true }))
    const idle = splitBoss(input({ own: 0, ready: false }))
    expect(waiting.own - waiting.band - 8).toBeGreaterThan(OWN_LINE_PX)
    expect(waiting.band).toBeLessThan(idle.band)
  })

  // Two and three heroes of a low window: a phone on its side, a laptop zoomed to 200 %.
  it.each([200, 230, 260, 300])(
    'in a room of %i px your board keeps a band of cards before the others draw more than a line of tiles',
    (room) => {
      for (const allies of [[10], [20, 20]]) {
        const split = splitBoss(input({ room, boss: 20, allies, own: 20 }))
        const yours = split.own - split.band - 8
        expect(yours).toBeGreaterThanOrEqual(Math.min(OWN_BAND_PX, split.own - 8 - TILE_LINE_PX) - 1e-6)
        expect(split.band === TILE_LINE_PX || yours >= OWN_BAND_PX).toBe(true)
      }
    },
  )

  it.each([200, 260, 340])(
    'squeezes into a room of %i px: boss capped, allies a strip, nothing over the room',
    (room) => {
      const split = splitBoss(input({ room, boss: 40, allies: [20, 20], own: 30 }))
      expect(split.opponents + split.own).toBeCloseTo(room, 5)
      expect(split.opponents).toBeLessThanOrEqual(room * BOSS_SIDE_MOST + 1e-6)
      expect([TILE_LINE_PX, ALLY_STRIP_PX].includes(split.band) || split.band >= ALLY_ROW_MIN_PX).toBe(true)
      expect(split.heroCard).toBe(0)
    },
  )

  it.each([2, 5])(
    'squeezed with %i crowded allies, your board keeps what it needs at the floor before the allies grow',
    (count) => {
      for (const room of [480, 600, 700]) {
        const split = splitBoss(
          input({ room, boss: 40, allies: Array.from({ length: count }, () => 40), own: 40 }),
        )
        const yours = split.own - split.band - 8
        const need = 24 + laneHeight(930, permanents(40), ladderOf(LANE_LIMITS).at(0))
        expect(yours).toBeGreaterThanOrEqual(Math.min(need, split.own - 8 - ALLY_ROW_MIN_PX) - 1e-6)
      }
    },
  )

  // The dev route's fight (`/dev/table?seats=4&boss=0`): three heroes of 40 permanents, squeezed or not.
  it.each([
    [2, 1024, 768],
    [3, 1024, 768],
    [3, 1280, 720],
    [3, 1400, 900],
    [3, 1530, 898],
    [3, 1873, 1047],
    [4, 1400, 900],
  ])(
    '%i heroes at 40 permanents at %i x %i: your lanes get the height they need',
    (heroes, width, height) => {
      const state = fixtureState(withBoss(buildFixture({ seats: heroes + 1 }), 0))
      const plan = planTable({
        viewport: { width, height },
        seatCount: heroes + 1,
        viewer: 0,
        sides: must(bossSidesOf(must(state.view))),
      })
      const regions = plan.regions
      const counts = {
        own: seatCounts(state, 0),
        theirs: plan.seats.boards.map((seat) => seatCounts(state, seat)),
        allies: plan.seats.allies.map((seat) => seatCounts(state, seat)),
        ownReady: true,
      }
      const { split } = bossSplitOf(regions, plan.seats, counts, 0, 0)
      const gap = counts.allies.length === 0 ? 0 : ZONE_GAP_PX
      // Your row less the allies' row, its gap, the row's padding and the board's.
      const lanes = split.own - split.band - gap - 2 * ZONE_GAP_PX - 2 * 4
      const ownWidth = regions.main.width - 2 * ZONE_GAP_PX - POD_COLUMN_PX - ZONE_GAP_PX - 2 * 4
      const card = split.heroCard > 0 ? split.heroCard : ladderOf(LANE_LIMITS).at(0)
      expect(lanes).toBeGreaterThanOrEqual(laneHeight(ownWidth, counts.own, card) - 1e-6)
    },
  )

  // Your pod column beside your board holds its chips whole (`OWN_POD_PX`) where the window has the room.
  it.each([
    [2, 1400, 900],
    [3, 1400, 900],
    [2, 1920, 1080],
    [3, 1920, 1080],
  ])('%i heroes at %i x %i: your row holds your whole pod column', (heroes, width, height) => {
    const state = fixtureState(withBoss(buildFixture({ seats: heroes + 1 }), 0))
    const plan = planTable({
      viewport: { width, height },
      seatCount: heroes + 1,
      viewer: 0,
      sides: must(bossSidesOf(must(state.view))),
    })
    const counts = {
      own: seatCounts(state, 0),
      theirs: plan.seats.boards.map((seat) => seatCounts(state, seat)),
      allies: plan.seats.allies.map((seat) => seatCounts(state, seat)),
      ownReady: true,
    }
    const { split } = bossSplitOf(plan.regions, plan.seats, counts, 0, 0)
    const gap = counts.allies.length === 0 ? 0 : ZONE_GAP_PX
    expect(split.own - split.band - gap - 2 * ZONE_GAP_PX).toBeGreaterThanOrEqual(OWN_POD_PX)
  })

  // `/dev/table?seats=4&boss=0&permanents=10` with the side column open: every hero's face stays whole (76 px and up).
  it.each([
    [3, 1400, 900, 76],
    [3, 1920, 1080, 76],
    [2, 1400, 900, 76],
    [4, 1400, 900, 56],
  ])(
    "%i heroes at 10 permanents at %i x %i draw cards of %i px or more, the allies' lanes inside their band and at their share of yours",
    (heroes, width, height, least) => {
      const state = fixtureState(withBoss(buildFixture({ seats: heroes + 1, permanents: 10 }), 0))
      const plan = planTable({
        viewport: { width, height },
        seatCount: heroes + 1,
        viewer: 0,
        sides: must(bossSidesOf(must(state.view))),
      })
      const regions = plan.regions
      const counts = {
        own: seatCounts(state, 0),
        theirs: plan.seats.boards.map((seat) => seatCounts(state, seat)),
        allies: plan.seats.allies.map((seat) => seatCounts(state, seat)),
        ownReady: true,
      }
      const { split, shares } = bossSplitOf(regions, plan.seats, counts, 0, 0)
      expect(split.heroCard).toBeGreaterThanOrEqual(least)
      expect(split.bossCard).toBeGreaterThanOrEqual(Math.floor(split.heroCard * 0.6))
      // Each ally's frame: its border and padding, the tile and its gap, the board's padding, then the lanes.
      const inner = regions.main.width - 2 * ZONE_GAP_PX
      const gaps = (counts.allies.length - 1) * ZONE_GAP_PX
      const sum = shares.reduce((a, b) => a + b, 0)
      // The allies draw `least` and their share of the rung your card draws (`allyLeast`) at the least.
      const room = split.band - 2 * ALLY_FRAME_PX - 60 - 2 * 4
      const allies = Math.max(least, allyLeast(split.heroCard))
      counts.allies.forEach((each, at) => {
        const lanes = ((inner - gaps) * (shares[at] ?? 0)) / sum - 2 * ALLY_FRAME_PX - 2 * 4
        expect(laneHeight(lanes, each, allies)).toBeLessThanOrEqual(room + 1e-6)
      })
    },
  )

  it('is total for a room that is not a number', () => {
    for (const room of [Number.NaN, -5, 0, Number.POSITIVE_INFINITY]) {
      const split = splitBoss(input({ room }))
      expect(Number.isFinite(split.opponents)).toBe(true)
      expect(Number.isFinite(split.own)).toBe(true)
    }
  })
})

describe("the boss's fair share", () => {
  it.each([560, 650, 800, 1100, 1500])(
    'keeps the boss at 60 percent of your card or more in a room of %i px where its board is like yours, short of its cap',
    (room) => {
      for (const allies of [[], [15], [15, 15], [15, 15, 15]]) {
        const split = splitBoss(input({ room, boss: 15, allies, own: 15 }))
        if (split.heroCard === 0 || split.opponents >= room * BOSS_SIDE_MOST - 1) continue
        expect(split.bossCard).toBeGreaterThanOrEqual(split.heroCard * BOSS_FAIR_SHARE * 0.9)
        expect(split.bossCard).toBeGreaterThanOrEqual(split.heroCard * 0.6)
      }
    },
  )

  it('gives way from held rows that left the boss under its share', () => {
    const shape = input({ room: 800, boss: 15, allies: [15], own: 15 })
    const fresh = splitBoss(shape)
    // A split drawn with the heroes' cards large and the boss's at the floor.
    const unfair = { ...fresh, bossCard: 44, heroCard: fresh.heroCard }
    const held = holdBoss(shape, unfair)
    expect(held.bossCard).toBeGreaterThanOrEqual(held.heroCard * 0.6)
    // A fair split held stays as it is.
    expect(holdBoss(shape, fresh)).toEqual(fresh)
  })

  it.each([
    // [room, boss permanents, minions, allies]
    [800, 34, [34], [34]],
    [900, 34, [34, 34], [34, 34]],
    [650, 20, [30], [10]],
    [1100, 15, [40], []],
  ])(
    'draws the boss board at 60 percent of your card or more where its minions sit at the floor (room %i)',
    (room, boss, minions, allies) => {
      const shape = input({ room, boss, minions, allies, own: 34 })
      const split = splitBoss(shape)
      if (split.bossCard === 0) return
      const lead = sideFit(shape, split).lead
      const { at, rungs } = ladderOf(LANE_LIMITS)
      const ownRoom = split.own - split.band - (allies.length === 0 ? 0 : shape.gap) - shape.ownChrome
      let own = at(0)
      for (let rung = 0; rung <= rungs; rung += 1)
        if (laneHeight(shape.own.width, shape.own.counts, at(rung), LANE_LIMITS) <= ownRoom) own = at(rung)
      expect(lead).toBeGreaterThanOrEqual(split.bossCard)
      expect(lead).toBeGreaterThanOrEqual(Math.floor(own * 0.6))
      expect(lead).toBeLessThanOrEqual(Math.max(split.bossCard, Math.max(own, split.heroCard) * BOSS_SCALE))
    },
  )

  it('leaves every board its own fit where the side has no card', () => {
    const shape = input({ room: 200, boss: 40, allies: [40, 40], own: 40 })
    expect(sideFit(shape, { ...splitBoss(shape), bossCard: 0 }).lead).toBe(0)
  })
})

describe("the boss's side's columns", () => {
  it('weighs the boss at least BOSS_SPAN minions and every board by its permanents', () => {
    expect(sideShares([NONE, NONE, permanents(30)])).toEqual([
      BOSS_SPAN * ALLY_MIN_SHARE,
      ALLY_MIN_SHARE,
      permanentsIn(permanents(30)),
    ])
    expect(sideShares([permanents(40)])).toEqual([permanentsIn(permanents(40))])
  })

  const width = 1600
  const regions = planTable({ viewport: { width, height: 1000 }, seatCount: 2, viewer: 0 }).regions
  it.each([
    { name: 'a full minion beside a full boss', theirs: [40, 40] },
    { name: 'an empty minion', theirs: [30, 0] },
    { name: 'a crowded minion beside an empty boss', theirs: [0, 40] },
    { name: 'two minions', theirs: [20, 20, 10] },
  ])(
    'gives the boss its share at the least and the minions the rest by theirs, filling the row: $name',
    ({ theirs }) => {
      const counts = {
        own: permanents(10),
        theirs: theirs.map(permanents),
        allies: [],
        ownReady: true,
      }
      const seats = { ...planTable({ viewport: { width, height: 1000 }, seatCount: 2, viewer: 0 }).seats }
      const plan = { ...seats, shape: 'boss' as const, boards: theirs.map((_, at) => at + 1), allies: [] }
      const { columns } = bossSplitOf(regions, plan, counts, 0, 0)
      const minions = theirs.length - 1
      const room = regions.main.width - 2 * ZONE_GAP_PX - minions * ZONE_GAP_PX
      expect(columns.reduce((a, b) => a + b, 0)).toBeCloseTo(room, 6)
      const shares = sideShares(counts.theirs)
      // Each column: its frame and padding (20 px), the boss's pod column beside its board, then the lanes.
      const lanes = columns.map((each, at) => each - 20 - (at === 0 ? POD_COLUMN_PX + ZONE_GAP_PX : 0))
      const total = lanes.reduce((a, b) => a + b, 0)
      const weight = shares.reduce((a, b) => a + b, 0)
      expect(must(lanes[0])).toBeGreaterThanOrEqual((total * must(shares[0])) / weight - 1e-6)
      lanes.slice(1).forEach((each, at) => {
        expect(each / must(lanes[1])).toBeCloseTo(must(shares[at + 1]) / must(shares[1]), 6)
      })
    },
  )

  // `/dev/table?seats=4&boss=1` at 1920 x 1080: a boss and a minion of 34 permanents each beside one ally.
  const full = permanents(34)
  const fight: BossSplitInput = {
    room: 827,
    boss: [board(688, full), board(688, full, 48)],
    bossChrome: 76,
    bossFloor: 172,
    allies: [board(1584, full)],
    allyChrome: 76,
    own: board(1416, full),
    ownChrome: 24,
    ownReady: true,
    ownFloor: 256,
    gap: 8,
  }
  it("widens the boss's board over its share for its card, the minion whole in the rest", () => {
    const split = splitBoss(fight)
    const side = sideFit(fight, split)
    const height = split.opponents - fight.bossChrome
    expect(must(side.widths[0])).toBeGreaterThan(688)
    expect(side.widths.reduce((a, b) => a + b, 0)).toBeCloseTo(2 * 688, 6)
    // The boss's card is the side's largest and its board holds it; the minion's lanes and wrapped pod line fit too.
    expect(side.lead).toBeGreaterThan(side.card)
    expect(laneHeight(must(side.widths[0]), full, side.lead)).toBeLessThanOrEqual(height)
    const minion = must(side.widths[1])
    const head = 48 + (minionOneRow(minion) ? MINION_ROWS_PX : 0)
    expect(head + laneHeight(minion, full, side.card)).toBeLessThanOrEqual(height)
    // Your card is not given up for it, the ally holds its share of yours and the boss stands over its minion.
    expect(split.heroCard).toBeGreaterThanOrEqual(90)
    const ally = Math.floor(split.heroCard * ALLY_SHARE) - 1
    expect(fight.allyChrome + laneHeight(1584, full, ally)).toBeLessThanOrEqual(split.band + 1e-6)
    expect(side.lead).toBeGreaterThanOrEqual(side.card + MINION_GAP_PX)
    expect(side.lead).toBeGreaterThanOrEqual(Math.floor(split.heroCard * 0.6))
  })

  it('draws the columns of the minions still playing at their widths, BOSS_SPAN shares without them', () => {
    expect(sideColumns([1, 2, 3], [], [600, 300, 300])).toBe('minmax(0, 1fr)')
    expect(sideColumns([1, 2, 3], [2, 3], undefined)).toBe(
      `minmax(0, ${BOSS_SPAN}fr) repeat(2, minmax(0, 1fr))`,
    )
    expect(sideColumns([1, 2, 3], [3], [700, 200, 400])).toBe('minmax(0, 700fr) minmax(0, 400fr)')
    expect(sideColumns([1, 2], [2], [Number.NaN, 400])).toBe(
      `minmax(0, ${BOSS_SPAN}fr) repeat(1, minmax(0, 1fr))`,
    )
  })
})

describe("the allies' share of your card", () => {
  it.each([
    [44, 44],
    [76, 46],
    [82, 50],
    [90, 54],
    [126, 76],
  ])('holds allies beside your %i px card at the %i px rung', (card, least) => {
    expect(allyLeast(card)).toBe(least)
    expect(least).toBeGreaterThanOrEqual(Math.min(card, card * ALLY_SHARE))
  })

  const full = permanents(34)
  // A five-seat fight at 1920 px: two allies side by side under the boss and one minion.
  const party = (room: number, allies: number): BossSplitInput => ({
    room,
    boss: [board(688, full), board(688, full, 48)],
    bossChrome: 76,
    bossFloor: 172,
    allies: Array.from({ length: allies }, () => board(allies === 1 ? 1584 : 780, full)),
    allyChrome: 76,
    own: board(1416, full),
    ownChrome: 24,
    ownReady: true,
    ownFloor: 256,
    gap: 8,
  })
  const drawn = (width: number, height: number): number => {
    const fit = fitLanes({ width, height }, full, 'near')
    return fit.scrolls ? 0 : rungAtMost(fit.cardWidth, LANE_LIMITS.minWidth)
  }
  it.each([1, 2])(
    'draws %i allies at their share of the card you draw in every room that plans cards',
    (allies) => {
      const short: number[] = []
      for (let room = 780; room <= 1500; room += 10) {
        const input = party(room, allies)
        const split = splitBoss(input)
        if (split.heroCard === 0) continue
        const own = drawn(1416, split.own - split.band - input.gap - input.ownChrome)
        const ally = drawn(must(input.allies[0]).width, split.band - input.allyChrome)
        if (ally < allyLeast(own)) short.push(room)
        expect(split.own - split.band - input.gap).toBeGreaterThanOrEqual(input.ownFloor)
      }
      expect(short).toEqual([])
    },
  )
})

describe("a minion's pod", () => {
  it.each([
    [0, false],
    [MINION_LINE_PX - 1, true],
    [MINION_LINE_PX, false],
    [2 * MINION_LINE_PX, false],
    [200, true],
  ])('over lanes %i px wide is two lines: %s', (width, narrow) => {
    expect(minionOneRow(width)).toBe(narrow)
  })

  it('reads the same verdict from its column, the frame left out, and none without a width', () => {
    const frame = 2 * 6 + 2 * 4
    expect(minionColumnOneRow(MINION_LINE_PX - 1 + frame)).toBe(true)
    expect(minionColumnOneRow(MINION_LINE_PX + frame)).toBe(false)
    expect(minionColumnOneRow(undefined)).toBe(false)
    expect(minionColumnOneRow(Number.NaN)).toBe(false)
  })
})

describe('allyShares', () => {
  it('weighs a column by its permanents, at least ALLY_MIN_SHARE', () => {
    expect(allyShares([NONE, permanents(2), permanents(10), permanents(30)])).toEqual([
      ALLY_MIN_SHARE,
      ALLY_MIN_SHARE,
      permanentsIn(permanents(10)),
      permanentsIn(permanents(30)),
    ])
  })
})

describe('the slim hand dock', () => {
  const sides: BossSides = { boss: 2, enemies: [2] }
  const windows = [
    { width: 2550, height: 1430 },
    { width: 1400, height: 900 },
    { width: 1280, height: 720 },
  ]

  it.each(windows)('is HAND_SLIM_PX high in boss mode with nothing in the hand at %j', (viewport) => {
    const plain = planTable({ viewport, seatCount: 3, viewer: 0, sides })
    const slim = planTable({ viewport, seatCount: 3, viewer: 0, sides, handSlim: true })
    expect(slim.regions.handSlim).toBe(true)
    expect(slim.regions.hand).toBe(HAND_SLIM_PX)
    expect(slim.regions.hand).toBeLessThanOrEqual(plain.regions.hand)
    // The boards get what the dock gives up.
    expect(slim.regions.opponents + slim.regions.own).toBeCloseTo(
      plain.regions.opponents + plain.regions.own + plain.regions.hand - HAND_SLIM_PX,
      5,
    )
    expect(gridRows(slim.regions)).toMatch(new RegExp(` ${HAND_SLIM_PX}px$`))
    expect(gridRows(plain.regions)).not.toMatch(new RegExp(` ${HAND_SLIM_PX}px$`))
  })

  it('leaves every other table as it is: grid mode, focus mode and a phone', () => {
    const viewport = { width: 1400, height: 900 }
    for (const input of [
      { viewport, seatCount: 3, viewer: 0 },
      { viewport, seatCount: 6, viewer: 0 },
      { viewport: { width: 390, height: 844 }, seatCount: 3, viewer: 0, sides },
    ]) {
      const slim = planTable({ ...input, handSlim: true })
      expect(slim.regions).toEqual(planTable(input).regions)
      expect(slim.regions.handSlim).toBeUndefined()
    }
    expect(regionSizes({ width: 390, height: 844 }, false, true).hand).toBeGreaterThan(HAND_SLIM_PX - 1)
  })
})
