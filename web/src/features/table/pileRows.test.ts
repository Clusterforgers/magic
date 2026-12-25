// Goal: the list of a pod's graveyard and exile puts what the viewer can play first, then what anybody can read to have a use or a holder, then the newest; it says why in words, tells nothing the cards do not say to every seat, and fits any height with every reason before a card that only lies there, the rest that matters counted.
import { describe, expect, it } from 'vitest'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { card } from '@/test-utils/cards'
import { cardTypesOf, fitPile, goalLine, graveyardGroups, graveyardUse, pileRows } from './pileRows'
import type { PileRow } from './pileRows'

const ability = (cost: string, effect: string) =>
  ({ cost, effect }) as unknown as NonNullable<ObjectView['activated']>[number]

describe('the use of a card in a graveyard', () => {
  it.each<[string, Partial<ObjectView>, string]>([
    ['flashback', { keywords: ['Flashback {2}{R}'] }, 'Flashback {2}{R}'],
    ['escape beside another keyword', { keywords: ['Trample', 'Escape'] }, 'Escape'],
    ['jump-start', { keywords: ['Jump-start'] }, 'Jump-start'],
    ['a keyword of the battlefield', { keywords: ['Flying', 'Haste'] }, ''],
    [
      'an ability that returns it',
      { activated: [ability('{1}{B}', 'Return this card from your graveyard to the battlefield tapped.')] },
      'Ability: {1}{B}',
    ],
    [
      'an ability whose cost exiles it',
      { activated: [ability('{2}, Exile this card from your graveyard', 'Draw a card.')] },
      'Ability: {2}',
    ],
    [
      'an ability on another card of a graveyard',
      { activated: [ability('{T}', 'Return target creature card from your graveyard to your hand.')] },
      '',
    ],
    ['a card without a word', {}, ''],
  ])('%s', (_, view, use) => {
    expect(graveyardUse({ id: 1, name: 'Card', ...view })).toBe(use)
  })
})

const at = { name: (seat: number) => ['Alice', 'Bo'][seat] ?? '', viewer: 0, holder: () => undefined }

describe('the order of the list', () => {
  const objects: Record<ObjectId, ObjectView> = Object.fromEntries(
    [
      card({ id: 1, name: 'Old' }),
      card({ id: 2, name: 'Looting', keywords: ['Flashback'] }),
      card({ id: 3, name: 'New' }),
      card({ id: 4, name: 'Legal' }),
      card({
        id: 5,
        name: 'Mine',
        playable: [{ player: 0, source: 'Stage', duration: 'until end of turn' }],
      }),
      card({ id: 6, name: 'Theirs', playable: [{ player: 1, source: 'Stage' }] }),
      card({ id: 7, name: 'Late', counters: [[{ Other: 'time' }, 1]] }),
      card({ id: 8, name: 'Gone' }),
      card({ id: 9, name: 'Held' }),
    ].map((view) => [view.id, view]),
  )
  const held = { ...at, holder: (id: ObjectId) => (id === 9 ? { name: 'Banisher Priest' } : undefined) }
  const rows = pileRows(
    [1, 2, 3, 4],
    [5, 6, 7, 8, 9],
    objects,
    new Set([4]),
    held as Parameters<typeof pileRows>[4],
  )

  it('is what can be played now, what has a use, what waits or is held, then the newest of each pile', () => {
    expect(rows.map(({ name, why }) => [name, why])).toEqual([
      ['Legal', ''],
      ['Looting', 'Flashback'],
      ['Theirs', 'Bo may play it'],
      ['Mine', 'Play until end of turn'],
      ['Held', 'Held: Banisher Priest'],
      ['Late', '1 time counter'],
      ['New', ''],
      ['Old', ''],
      ['Gone', ''],
    ])
  })

  it('knows a card it cannot see as face down alone', () => {
    const [hidden] = pileRows([], [77], {}, new Set(), at)
    expect(hidden).toMatchObject({ name: 'Face-down card', now: false, use: false, why: '' })
  })
})

describe('what fits', () => {
  const SIZES = { line: 20, tall: 34, caption: 18 }
  const row = (id: number, kind: 'use' | 'held' | 'plain', zone: PileRow['zone']): PileRow => ({
    id,
    zone,
    name: `Card ${id}`,
    now: false,
    use: kind === 'use',
    why: kind === 'plain' ? '' : 'Why',
    words: '',
  })
  const mix = (uses: number, held: number, plain: number): PileRow[] => [
    ...Array.from({ length: uses }, (_, id) => row(id, 'use', id % 3 === 2 ? 'exile' : 'graveyard')),
    ...Array.from({ length: held }, (_, id) => row(100 + id, 'held', 'exile')),
    ...Array.from({ length: plain }, (_, id) => row(200 + id, 'plain', id % 2 === 0 ? 'graveyard' : 'exile')),
  ]
  const MIXES = [mix(0, 0, 0), mix(0, 0, 80), mix(2, 0, 3), mix(1, 4, 0), mix(6, 5, 80), mix(30, 0, 0)]

  it('never passes the height, never drops a card that matters without counting it, and puts none before it', () => {
    for (const rows of MIXES)
      for (let height = 0; height <= 500; height += 7) {
        const fit = fitPile(rows, height, SIZES)
        const lines = [...fit.graveyard, ...fit.exile]
        const used =
          lines.reduce((sum, { told }) => sum + (told ? SIZES.tall : SIZES.line), 0) +
          (fit.exile.length > 0 ? SIZES.caption : 0)
        expect(used).toBeLessThanOrEqual(height)
        const matter = rows.filter((one) => one.why !== '').length
        const shown = lines.filter((line) => line.row.why !== '').length
        if (lines.length > 0) expect(shown + fit.more).toBe(matter)
        if (shown < matter) expect(lines.every((line) => line.row.why !== '')).toBe(true)
      }
  })

  it('keeps each pile to its own cards, told ones first', () => {
    for (const rows of MIXES) {
      const fit = fitPile(rows, 300, SIZES)
      for (const zone of ['graveyard', 'exile'] as const)
        expect(fit[zone].every((line) => line.row.zone === zone)).toBe(true)
    }
  })

  it('gives every card that matters its reason where there is room', () => {
    const fit = fitPile(mix(2, 2, 4), 400, SIZES)
    expect([...fit.graveyard, ...fit.exile].filter((line) => line.told)).toHaveLength(4)
    expect(fit.more).toBe(0)
  })
})

describe('the groups of a graveyard’s list', () => {
  const looting = card({ id: 1, name: 'Looting', types: ['Sorcery'], keywords: ['Flashback'] })
  const bear = card({ id: 2, name: 'Bear', types: ['Creature'] })
  const relic = card({ id: 3, name: 'Relic', types: ['Artifact', 'Creature'] })

  it.each([
    ['none that can be used: one row without a title', [bear, relic], [['', [2, 3]]]],
    [
      'the usable first, the rest in their order',
      [bear, looting, relic],
      [
        ['Can be used from the graveyard', [1]],
        ['Other cards', [2, 3]],
      ],
    ],
    ['only usable ones', [looting], [['Can be used from the graveyard', [1]]]],
  ])('%s', (_, cards, groups) => {
    expect(graveyardGroups(cards).map(({ title, ids }) => [title, ids])).toEqual(groups)
  })

  it('counts each card type once', () => {
    expect(cardTypesOf([looting, bear, relic, { id: 9 }])).toEqual(['Artifact', 'Creature', 'Sorcery'])
    expect(cardTypesOf([])).toEqual([])
  })
})

describe('goalLine', () => {
  const nameOf = (id: number): string => ['Beastie', 'Werebear', 'Fate', 'Mongoose', 'Beastie'][id] ?? ''
  it.each([
    [3, 4, 'card types', [0], '3 of 4 card types for Beastie'],
    [0, 7, 'cards', [1, 2], '0 of 7 cards for Werebear, Fate'],
    [7, 7, 'cards', [1], '7 cards reached for Werebear'],
    [31, 7, 'cards', [0, 4], '7 cards reached for Beastie'],
    [
      1,
      2,
      'instant or sorcery cards',
      [0, 1, 2, 3],
      '1 of 2 instant or sorcery cards for Beastie, Werebear, Fate and 1 more',
    ],
  ])('%i of %i %s asked by %j', (have, need, what, cards, line) => {
    expect(goalLine({ have, need, what, cards }, nameOf)).toBe(line)
  })
})
