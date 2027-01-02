// Goal: a pod column keeps its design width up to a 1920x1080 window and grows with a larger one in whole steps, never past its cap; and the seat arrangement is right for every table size from 2 up (12, 13 and 64 seats among them) and every viewer seat: opponents in turn order after the viewer, grid mode with 1 to 3 columns, focus mode with one large opponent and a tile for each, and a default focus that follows the turn.
import { describe, expect, it } from 'vitest'
import {
  arrangeSeats,
  COMPACT_FROM_SEATS,
  defaultFocus,
  defaultMode,
  GRID_MAX_SEATS,
  opponentsOf,
  POD_COLUMN_PX,
  POD_SCALE_MOST,
  podColumnPx,
  podScale,
  regionSizes,
} from './layout'
import type { FocusContext, TableMode } from './layout'

const COUNTS = [...Array.from({ length: 11 }, (_, index) => index + 2), 13, 16, 24, 40, 64]
const viewersOf = (count: number): number[] => Array.from({ length: count }, (_, viewer) => viewer)
const MODES: TableMode[] = ['grid', 'focus']

describe('the pod column by the screen', () => {
  it.each([
    ['a phone', 390, 844, 168],
    ['a small laptop', 1280, 720, 168],
    ['1400x900', 1400, 900, 168],
    ['1920x1080', 1920, 1080, 168],
    ['a wide and low window: the height holds it', 2560, 1080, 168],
    ['a narrow and high window: the width holds it', 1920, 1440, 168],
    ['2560x1440', 2560, 1440, 224],
    ['4K: the cap', 3840, 2160, 252],
  ])('is as wide as the window asks on %s', (_name, width, height, column) => {
    const { main } = regionSizes({ width, height })
    expect(podColumnPx(main)).toBe(column)
    expect(podScale(main)).toBe(column / POD_COLUMN_PX)
  })

  it('never shrinks as the window grows, steps by 4 px and stays between its design width and its cap', () => {
    let last = 0
    for (let width = 320; width <= 4200; width += 20) {
      const column = podColumnPx(regionSizes({ width, height: (width * 9) / 16 }).main)
      expect(column % 4).toBe(0)
      expect(column).toBeGreaterThanOrEqual(Math.max(last, POD_COLUMN_PX))
      expect(column).toBeLessThanOrEqual(POD_COLUMN_PX * POD_SCALE_MOST)
      last = column
    }
    expect(podColumnPx({ width: Number.NaN, height: -1 })).toBe(POD_COLUMN_PX)
  })
})

describe('defaultMode', () => {
  it.each(COUNTS)('picks the mode of a table of %i seats by the grid limit', (count) => {
    expect(defaultMode(count)).toBe(count <= GRID_MAX_SEATS ? 'grid' : 'focus')
  })

  it('uses grid for up to 4 seats and focus from 5', () => {
    expect([2, 3, 4].map(defaultMode)).toEqual(['grid', 'grid', 'grid'])
    expect([5, 8, 12, 13, 24, 64].map(defaultMode)).toEqual(Array(6).fill('focus'))
  })
})

describe('opponentsOf', () => {
  it.each(COUNTS)(
    'lists every other seat once, in turn order, at a table of %i for every viewer',
    (count) => {
      for (const viewer of viewersOf(count)) {
        const opponents = opponentsOf(count, viewer)
        expect(opponents, `viewer ${viewer}`).toHaveLength(count - 1)
        expect(opponents, `viewer ${viewer}`).not.toContain(viewer)
        expect(new Set(opponents).size, `viewer ${viewer}`).toBe(count - 1)
        expect(opponents[0], `viewer ${viewer}`).toBe((viewer + 1) % count)
        expect(opponents.at(-1), `viewer ${viewer}`).toBe((viewer + count - 1) % count)
        expect(
          opponents.every((seat) => seat >= 0 && seat < count),
          `viewer ${viewer}`,
        ).toBe(true)
      }
    },
  )

  it('wraps past the last seat', () => {
    expect(opponentsOf(4, 2)).toEqual([3, 0, 1])
    expect(opponentsOf(2, 1)).toEqual([0])
  })

  it('has nobody to play against alone at the table', () => {
    expect(opponentsOf(1, 0)).toEqual([])
    expect(opponentsOf(0, 0)).toEqual([])
  })
})

describe('arrangeSeats in grid mode', () => {
  it.each(COUNTS)('draws every opponent with 1 to 3 columns at a table of %i for every viewer', (count) => {
    for (const viewer of viewersOf(count)) {
      const plan = arrangeSeats({ seatCount: count, viewer, mode: 'grid' })
      expect(plan.mode).toBe('grid')
      expect(plan.viewer).toBe(viewer)
      expect(plan.boards, `viewer ${viewer}`).toEqual(opponentsOf(count, viewer))
      expect(plan.opponents).toEqual(plan.boards)
      expect(plan.tiles).toEqual([])
      expect(plan.focused).toBeNull()
      expect(plan.columns).toBe(Math.min(3, count - 1))
      expect(plan.compact).toBe(count >= COMPACT_FROM_SEATS)
    }
  })

  it.each([
    [2, 1],
    [3, 2],
    [4, 3],
    [5, 3],
    [12, 3],
  ])('uses %i seats in %i columns', (count, columns) => {
    expect(arrangeSeats({ seatCount: count, viewer: 0, mode: 'grid' }).columns).toBe(columns)
  })

  it('ignores a focus in grid mode', () => {
    const plan = arrangeSeats({ seatCount: 4, viewer: 0, mode: 'grid', focus: 2 })
    expect(plan.focused).toBeNull()
    expect(plan.boards).toEqual([1, 2, 3])
  })

  it('is the mode of a table of up to 4 seats when none is given', () => {
    for (const count of [2, 3, 4]) expect(arrangeSeats({ seatCount: count, viewer: 0 }).mode).toBe('grid')
  })
})

describe('arrangeSeats in focus mode', () => {
  it.each(COUNTS)(
    'shows one large opponent and a tile for each at a table of %i for every viewer',
    (count) => {
      for (const viewer of viewersOf(count)) {
        const plan = arrangeSeats({ seatCount: count, viewer, mode: 'focus' })
        expect(plan.mode).toBe('focus')
        expect(plan.tiles, `viewer ${viewer}`).toEqual(opponentsOf(count, viewer))
        expect(plan.columns).toBe(1)
        expect(plan.focused, `viewer ${viewer}`).not.toBeNull()
        expect(plan.focused).not.toBe(viewer)
        expect(plan.tiles).toContain(plan.focused)
        expect(plan.boards).toEqual([plan.focused])
      }
    },
  )

  it('is the mode of a table of 5 or more seats when none is given', () => {
    for (const count of [5, 8, 12]) expect(arrangeSeats({ seatCount: count, viewer: 0 }).mode).toBe('focus')
  })

  it.each(COUNTS)('honours any chosen opponent at a table of %i for every viewer', (count) => {
    for (const viewer of viewersOf(count)) {
      for (const focus of opponentsOf(count, viewer)) {
        const plan = arrangeSeats({ seatCount: count, viewer, mode: 'focus', focus })
        expect(plan.focused, `viewer ${viewer} focus ${focus}`).toBe(focus)
        expect(plan.boards).toEqual([focus])
      }
    }
  })

  it.each([
    ['the viewer', 2],
    ['a seat that is not at the table', 40],
    ['a negative seat', -1],
  ])('falls back to the default when asked to focus %s', (_what, focus) => {
    const context = { active: 4, acting: null, kept: null, eliminated: [] }
    const plan = arrangeSeats({ seatCount: 6, viewer: 2, mode: 'focus', focus, context })
    expect(plan.focused).toBe(4)
  })

  it('marks cards compact from 8 seats whatever the mode', () => {
    for (const mode of MODES) {
      expect(arrangeSeats({ seatCount: 7, viewer: 0, mode }).compact).toBe(false)
      expect(arrangeSeats({ seatCount: 8, viewer: 0, mode }).compact).toBe(true)
    }
  })
})

describe('defaultFocus', () => {
  const none = { active: null, acting: null, kept: null, eliminated: [] }

  it.each<[string, number, Partial<FocusContext>, number]>([
    ['the active player, whoever acts', 0, { active: 3, acting: 5, kept: 2 }, 3],
    ['the one whose spell is on top in the turn of the viewer', 0, { active: 0, acting: 5, kept: 2 }, 5],
    ['the one shown until now when only the viewer acts', 0, { active: 0, acting: 0, kept: 2 }, 2],
    ['the one shown until now when the stack is empty', 0, { active: 0, kept: 4 }, 4],
    ['the next seat when nobody was shown', 4, { active: 4 }, 5],
    ['the next seat round the table', 5, { active: 5 }, 0],
    ['the next seat when the viewer is the one kept', 2, { kept: 2 }, 3],
    ['the next one left when the one shown has lost', 0, { active: 0, kept: 1, eliminated: [1, 2] }, 3],
  ])('follows %s', (_what, viewer, context, seat) => {
    expect(defaultFocus(6, viewer, { ...none, ...context })).toBe(seat)
  })

  it('still names a seat when every opponent has lost', () => {
    expect(defaultFocus(3, 0, { ...none, eliminated: [1, 2] })).toBe(1)
  })

  it('names nobody when the viewer is alone', () => {
    expect(defaultFocus(1, 0)).toBeNull()
  })

  it('keeps the turn in view even when the active player has lost', () => {
    expect(defaultFocus(5, 0, { ...none, active: 2, eliminated: [2] })).toBe(2)
  })
})

describe('arrangeSeats on bad input', () => {
  it.each([
    [0, 0],
    [1, 0],
    [3, 7],
    [3, -2],
    [Number.NaN, 0],
  ])('never throws for %s seats and viewer %s', (count, viewer) => {
    for (const mode of MODES) {
      const plan = arrangeSeats({ seatCount: count, viewer, mode })
      expect(plan.columns).toBeGreaterThanOrEqual(1)
      expect(plan.columns).toBeLessThanOrEqual(3)
      expect(plan.opponents).not.toContain(plan.viewer)
    }
  })

  it('keeps the viewer in range by wrapping', () => {
    expect(arrangeSeats({ seatCount: 3, viewer: 7 }).viewer).toBe(1)
    expect(arrangeSeats({ seatCount: 3, viewer: -2 }).viewer).toBe(1)
  })
})
