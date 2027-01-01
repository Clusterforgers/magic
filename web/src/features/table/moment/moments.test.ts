// Goal: a batch's public reveals and rolls become moments for every seat (a look or a hidden event never does, nor what the viewer holds in hand or was just asked about), a reveal is sized to the window, and a roll's faces end on the result.
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { ObjectView, Zone } from '@/protocol/generated'
import { buildFixture } from '../dev/fixture'
import {
  dieShape,
  diePoints,
  MOST_MOMENTS,
  momentsOf,
  revealWidth,
  rollFaces,
  wentWords,
  withMoments,
} from './moments'
import type { Moment } from './moments'

const card = buildFixture({ seats: 2 }).view.objects[0] as ObjectView
const entry = (seq: number, event: LogEntry['event'], seen?: readonly ObjectView[]): LogEntry =>
  seen === undefined ? { seq, event } : { seq, event, seen }
const nameOf = (): string | undefined => undefined

describe('momentsOf', () => {
  it.each([
    [
      'a public reveal with its cards',
      entry(1, { Public: { Revealed: { player: 1, cards: [card.id] } } }, [card]),
      'reveal',
    ],
    ['a die roll', entry(2, { Public: { DieRolled: { player: 1, sides: 20, result: 7 } } }), 'roll'],
    [
      'a die rolled by hand',
      entry(3, { Public: { ManualRolled: { player: 0, kind: { Die: { sides: 6 } }, result: 4 } } }),
      'roll',
    ],
  ] as const)('%s makes one %s moment', (_, logged, kind) => {
    const moments = momentsOf({ entries: [logged], nameOf, viewer: 0 })
    expect(moments.map((m) => m.kind)).toEqual([kind])
  })

  it.each([
    [
      'a reveal whose cards the view never held',
      entry(1, { Public: { Revealed: { player: 1, cards: [9] } } }),
    ],
    [
      'a look at the library',
      entry(2, { Public: { LibraryLooked: { player: 0, cards: [card.id] } } }, [card]),
    ],
    [
      'a roll of a die with no faces',
      entry(3, { Public: { DieRolled: { player: 0, sides: 0, result: 0 } } }),
    ],
  ])('%s makes none', (_, logged) => {
    expect(momentsOf({ entries: [logged], nameOf, viewer: 0 })).toEqual([])
  })

  it.each([
    ['their own hand', 0, ['Hand', 'Hand'], 0, 0],
    ["another's hand", 1, ['Hand', 'Hand'], 0, 1],
    ['their own library', 0, ['Library', 'Library'], 0, 1],
    ['their hand and library', 0, ['Hand', 'Library'], 0, 1],
    ['a hand, to a spectator', 0, ['Hand', 'Hand'], null, 1],
  ] as const)('a reveal of %s', (_, owner, zones, viewer, count) => {
    const shown = zones.map((zone): ObjectView => ({
      ...card,
      owner,
      zone: zone === 'Hand' ? { Hand: owner } : { Library: owner },
    }))
    const logged = entry(
      1,
      { Public: { Revealed: { player: owner, cards: shown.map((one) => one.id) } } },
      shown,
    )
    expect(momentsOf({ entries: [logged], nameOf, viewer })).toHaveLength(count)
  })

  it.each([
    ['their own, just asked about', 0, [0, 1], 0],
    ['their own, one of them not asked about', 0, [0], 1],
    ['their own, never asked about', 0, undefined, 1],
    ["another's, though asked about", 1, [0, 1], 1],
  ] as const)('a reveal of cards from a library, %s', (_, player, asked, count) => {
    const shown = [0, 1].map((id): ObjectView => ({ ...card, id, zone: { Library: player } }))
    const logged = entry(1, { Public: { Revealed: { player, cards: [0, 1] } } }, shown)
    const moments = momentsOf({
      entries: [logged],
      nameOf,
      viewer: 0,
      ...(asked === undefined ? {} : { asked: new Set(asked) }),
    })
    expect(moments).toHaveLength(count)
  })

  it.each([
    ['in the batch', true],
    ['before a question in between', false],
  ])('a reveal says the spell that began to resolve %s', (_, inside) => {
    const began = entry(1, { Public: { ResolutionBegan: { object: 70 } } } as LogEntry['event'])
    const shown = entry(2, { Public: { Revealed: { player: 1, cards: [card.id] } } }, [card])
    const [moment] = momentsOf({
      entries: inside ? [began, shown] : [shown],
      earlier: inside ? [] : [began],
      nameOf: (id) => (id === 70 ? 'Cultivate' : undefined),
      viewer: 0,
    })
    expect(moment).toMatchObject({ kind: 'reveal', key: '2', why: 'Cultivate' })
  })

  it.each([
    ['Heads', 'Heads', true],
    ['Heads', 'Tails', false],
    ['Tails', 'Heads', false],
    ['Tails', 'Tails', true],
  ] as const)('a flip called %s that comes up %s keeps the call and the result', (call, side, won) => {
    const [moment] = momentsOf({
      entries: [entry(6, { Public: { CoinFlipped: { player: 1, won, call, side } } })],
      nameOf,
      viewer: 0,
    })
    expect(moment).toEqual({ kind: 'coin', key: '6', player: 1, side, call: { side: call, won }, why: null })
  })

  it.each([
    [1, 'Heads'],
    [2, 'Tails'],
  ] as const)('a coin flipped by hand to %i comes up %s with no call', (result, side) => {
    const [moment] = momentsOf({
      entries: [entry(7, { Public: { ManualRolled: { player: 0, kind: { Coin: {} }, result } } })],
      nameOf,
      viewer: 0,
    })
    expect(moment).toMatchObject({ kind: 'coin', player: 0, side, call: null })
  })

  it('keeps who rolled and the result', () => {
    const [moment] = momentsOf({
      entries: [entry(5, { Public: { DieRolled: { player: 1, sides: 20, result: 13 } } })],
      nameOf,
      viewer: 0,
    })
    expect(moment).toMatchObject({ kind: 'roll', player: 1, sides: 20, result: 13, key: '5' })
  })
})

describe('wentWords', () => {
  const moved = (seq: number, object: number, to: Zone): LogEntry =>
    entry(seq, { Public: { ZoneChanged: { object, from: { Library: 0 }, to, cause: 'Moved' } } })
  it.each<[string, LogEntry[], string | null]>([
    ['nothing since', [], null],
    ['a move before the reveal', [moved(3, 7, 'Exile')], null],
    ['another card', [moved(6, 8, 'Exile')], null],
    ['a graveyard', [moved(6, 7, { Graveyard: 0 })], 'went to graveyard'],
    ['a hand', [moved(6, 7, { Hand: 0 })], 'went to hand'],
    ['a library', [moved(6, 7, { Library: 0 })], 'back in library'],
    ['the battlefield', [moved(6, 7, 'Battlefield')], 'on the battlefield'],
    ['the last of two moves', [moved(6, 7, 'Exile'), moved(7, 7, 'Stack')], 'cast'],
    [
      'a move in secret',
      [entry(6, { Hidden: { ZoneChanged: { from: { Library: 0 }, to: { Hand: 0 }, cause: 'Moved' } } })],
      null,
    ],
  ])('%s', (_what, log, words) => {
    expect(wentWords(log, 5, 7)).toBe(words)
  })
})

describe('withMoments', () => {
  it('keeps the newest few', () => {
    const roll = (n: number): Moment => ({
      kind: 'roll',
      key: `${n}`,
      player: 0,
      sides: 6,
      result: 1,
      why: null,
    })
    const kept = withMoments([roll(1), roll(2), roll(3)], [roll(4), roll(5)])
    expect(kept.map((m) => m.key)).toEqual(['3', '4', '5'])
    expect(kept).toHaveLength(MOST_MOMENTS)
  })
})

describe('reveals of one ability', () => {
  const reveal = (key: number, player: number, why: string | null, ...ids: number[]): Moment => ({
    kind: 'reveal',
    key: `${key}`,
    player,
    cards: ids.map((id) => ({ ...card, id })),
    from: key,
    why,
  })
  const shape = (moments: readonly Moment[]): unknown =>
    moments.map((one) =>
      one.kind === 'reveal' ? [one.key, one.from, one.cards.map(({ id }) => id)] : one.kind,
    )
  it.each<[string, Moment[], Moment[], unknown]>([
    ['join in one window', [reveal(5, 1, 'Hakbal', 7)], [reveal(8, 1, 'Hakbal', 9)], [['8', 5, [7, 9]]]],
    ['in one batch', [], [reveal(5, 1, 'Hakbal', 7), reveal(8, 1, 'Hakbal', 9)], [['8', 5, [7, 9]]]],
    ['a card twice is one', [reveal(5, 1, 'Hakbal', 7)], [reveal(8, 1, 'Hakbal', 7)], [['8', 5, [7]]]],
    [
      'another player keeps a window',
      [reveal(5, 1, 'Hakbal', 7)],
      [reveal(8, 2, 'Hakbal', 9)],
      [
        ['5', 5, [7]],
        ['8', 8, [9]],
      ],
    ],
    [
      'without a reason each stands alone',
      [reveal(5, 1, null, 7)],
      [reveal(8, 1, null, 9)],
      [
        ['5', 5, [7]],
        ['8', 8, [9]],
      ],
    ],
  ])('%s', (_what, current, more, expected) => {
    expect(shape(withMoments(current, more))).toEqual(expected)
  })
})

describe('revealWidth', () => {
  it.each([
    [1, { width: 1873, height: 1047 }, 150, false],
    [1, { width: 1400, height: 900 }, 150, false],
    [3, { width: 1024, height: 768 }, 106, true],
    [3, { width: 1024, height: 768 }, 133, false],
    [1, { width: 1400, height: 500 }, 82, false],
    [8, { width: 1400, height: 900 }, 150, false],
    [3, { width: 390, height: 844 }, 96, false],
    [1, { width: 390, height: 844 }, 96, false],
    [8, { width: 390, height: 844 }, 72, false],
    [30, { width: 390, height: 700 }, 72, false],
  ])('%i cards in %j are %i px wide', (count, window, expected, crowded) => {
    expect(revealWidth(count, window, crowded)).toBe(expected)
  })
})

describe('rollFaces', () => {
  it.each([
    [20, 20],
    [6, 1],
    [2, 2],
    [1, 1],
    [100, 57],
  ])('a d%i ends on %i with faces on the die, and a big die never repeats a face', (sides, result) => {
    const faces = rollFaces(sides, result, 'k')
    expect(faces.at(-1)).toBe(result)
    expect(faces.every((f) => f >= 1 && f <= sides)).toBe(true)
    if (sides > 20) faces.slice(1).forEach((f, i) => expect(f).not.toBe(faces[i]))
  })

  it('shows every seat the same faces', () => {
    expect(rollFaces(20, 3, 'same')).toEqual(rollFaces(20, 3, 'same'))
  })
})

describe('dieShape', () => {
  it.each([
    [4, 'triangle'],
    [6, 'square'],
    [20, 'hexagon'],
    [7, 'circle'],
  ] as const)('a d%i is a %s', (sides, shape) => {
    expect(dieShape(sides)).toBe(shape)
    expect(diePoints(shape) === null).toBe(shape === 'circle')
  })
})
