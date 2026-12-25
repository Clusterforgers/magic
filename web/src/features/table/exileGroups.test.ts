// Goal: an exile pile is grouped by who may play its cards and by the permanent that holds them, the viewer's own first and the rest last, each card in exactly one group in the order of the pile, for every seat that looks and a spectator; a pile with neither has no headings.
import { describe, expect, it } from 'vitest'
import type { ObjectView, PlayableView } from '@/protocol/generated'
import { exileGroups, holdersOf } from './exileGroups'

const NAMES = ['Ana', 'Bo', 'Cy']
const priest = { id: 50, name: 'Banisher Priest', controller: 0 }
const other = { id: 51, name: 'Banisher Priest', controller: 1 }
const gonti = { id: 52, name: 'Gonti, Lord of Luxury', controller: 1 }

const play = (player: number, source: string, duration?: string): PlayableView => ({
  player,
  source,
  by: player,
  ...(duration === undefined ? {} : { duration }),
})

const cards = [
  { id: 1 },
  { id: 2, playable: [play(0, 'Light Up the Stage', 'until the end of your next turn')] },
  { id: 3 },
  { id: 4, playable: [play(1, gonti.name)] },
  { id: 5, playable: [play(0, 'Light Up the Stage', 'until the end of your next turn')] },
  { id: 6 },
  { id: 7 },
]
const holders = new Map([
  [3, priest],
  [4, gonti],
  [6, priest],
  [7, other],
])

const shown = (viewer: number | null) =>
  exileGroups(cards, {
    viewer,
    name: (seat) => NAMES[seat] ?? '?',
    holder: (id) => holders.get(id),
  }).map(({ title, ids }) => [title, ids])

describe('the groups of an exile pile', () => {
  it.each([
    [
      0,
      [
        ['You may play until the end of your next turn (Light Up the Stage)', [2, 5]],
        ["Bo may play, held by Bo's Gonti, Lord of Luxury", [4]],
        ['Held by your Banisher Priest', [3, 6]],
        ["Held by Bo's Banisher Priest", [7]],
        ['Other cards', [1]],
      ],
    ],
    [
      1,
      [
        ['You may play, held by your Gonti, Lord of Luxury', [4]],
        ["Ana may play until the end of Ana's next turn (Light Up the Stage)", [2, 5]],
        ["Held by Ana's Banisher Priest", [3, 6]],
        ['Held by your Banisher Priest', [7]],
        ['Other cards', [1]],
      ],
    ],
    [
      null,
      [
        ["Ana may play until the end of Ana's next turn (Light Up the Stage)", [2, 5]],
        ["Bo may play, held by Bo's Gonti, Lord of Luxury", [4]],
        ["Held by Ana's Banisher Priest", [3, 6]],
        ["Held by Bo's Banisher Priest", [7]],
        ['Other cards', [1]],
      ],
    ],
  ])('for seat %s', (viewer, expected) => {
    expect(shown(viewer)).toEqual(expected)
  })

  it('has no heading where nobody may play a card and nothing holds one', () => {
    const at = { viewer: 0, name: () => 'Ana', holder: () => undefined }
    expect(exileGroups([{ id: 1 }, { id: 2 }], at)).toEqual([
      expect.objectContaining({ title: '', ids: [1, 2] }),
    ])
    expect(exileGroups([], at)).toEqual([])
  })

  it('finds what each permanent holds', () => {
    const objects = [{ ...priest, exiled_with: [3, 6] }, { ...gonti }] as unknown as ObjectView[]
    const found = holdersOf(objects)
    expect([...found].map(([id, holder]) => [id, holder.id])).toEqual([
      [3, 50],
      [6, 50],
    ])
  })
})
