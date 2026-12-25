// Goal: a player's title comes from what they do most beyond the others: every counted title and every style title is reachable, a few games stay near the middle, no two friends share a title but the two for nothing yet, the order of the friends changes nothing, and no title or its reason speaks of losing or being weak.
import { describe, expect, it } from 'vitest'
import type { PlayerStats, StatKey, StyleValue } from '@/protocol/generated'
import { fixtureApi, WIRE } from './dev/fixture'
import { loadCircle } from './model'
import type { Friend } from './model'
import { besideOthers, FIGURE_TITLES, flavourOf, lead, STYLE_TITLES, titlesOf } from './titles'

type Own = Partial<Record<StatKey, { total: number; others?: number }>>

function friend(user: string, games: number, own: Own = {}, axes: StyleValue[] = []): Friend {
  const stats: PlayerStats = {
    ...WIRE.empty,
    user,
    kind: 'people',
    games,
    figures: Object.entries(own).map(([key, figure]) => ({
      key: key as StatKey,
      games,
      best: 1,
      best_game: 'g',
      ...figure,
    })),
    style: { needed: 5, axes },
  }
  return { user, you: false, stats }
}
const titleOf = (one: Friend) => titlesOf([one]).get(one.user)

describe('one title', () => {
  it.each(FIGURE_TITLES.map((rule) => [rule.title, rule] as const))(
    '%s goes to the player who does twice as much',
    (_, rule) => {
      const title = titleOf(friend('ana', 20, { [rule.key]: { total: 200, others: 5 } }))
      expect(title).toMatchObject({
        title: rule.title,
        why: `10 ${rule.unit}. The others average 5.`,
      })
    },
  )

  it.each(STYLE_TITLES.map((rule) => [rule.title, rule] as const))(
    '%s goes to the player at that end of the style, once it is sure',
    (_, rule) => {
      const axis = { key: rule.style, value: 60 * rule.end, sure: 80, games: 20 }
      expect(titleOf(friend('ana', 20, {}, [axis]))?.title).toBe(rule.title)
      expect(titleOf(friend('ana', 20, {}, [{ ...axis, sure: 20 }]))?.title).toBe('Bit of Everything')
      expect(titleOf(friend('ana', 20, {}, [{ ...axis, value: 10 * rule.end }]))?.title).toBe(
        'Bit of Everything',
      )
    },
  )

  it.each([
    [
      'too few games',
      4,
      { attacks: { total: 90, others: 2 } },
      'New at the Table',
      'After 1 more game this says how ana plays.',
    ],
    ['nothing beyond the others', 20, { attacks: { total: 100, others: 5 } }, 'Bit of Everything', ''],
    ['nobody to compare with', 20, { attacks: { total: 100 } }, 'Bit of Everything', ''],
    ['one lucky thing', 6, { counterspells: { total: 3, others: 0 } }, 'Bit of Everything', ''],
  ])('%s gives no title of a kind of play', (_, games, own, title, why) => {
    const found = titleOf(friend('ana', games, own))
    expect(found?.title).toBe(title)
    expect(found?.why).toContain(why)
  })

  it('pulls a few games towards the others and leaves many alone', () => {
    const rate = (games: number) =>
      lead(friend('a', games, { attacks: { total: games * 10, others: 5 } }).stats, 'attacks')
    expect(rate(5)).toBeLessThan(rate(20))
    expect(rate(20)).toBeLessThan(rate(500))
    expect(rate(500)).toBeCloseTo(1, 1)
  })

  it('leaves the others out where nobody else is known', () => {
    expect(besideOthers(14.2, 'tokens a game', undefined)).toBe('14 tokens a game.')
  })
})

describe('the titles of a circle', () => {
  it('gives the one who does more of it the title and the other their next one', () => {
    const titles = titlesOf([
      friend('ana', 20, { attacks: { total: 160, others: 5 }, tokens: { total: 140, others: 5 } }),
      friend('bo', 20, { attacks: { total: 200, others: 5 } }),
    ])
    expect([...titles].map(([user, { title }]) => [user, title])).toEqual(
      expect.arrayContaining([
        ['ana', 'Token Hoarder'],
        ['bo', 'Restless Raider'],
      ]),
    )
  })

  it('never gives one twice and does not depend on the order', async () => {
    const { friends } = await loadCircle(fixtureApi())
    const titles = titlesOf(friends)
    const kinds = [...titles.values()]
      .map(({ title }) => title)
      .filter((title) => title !== 'New at the Table' && title !== 'Bit of Everything')
    expect(new Set(kinds).size).toBe(kinds.length)
    expect(titles.size).toBe(friends.length)
    const turned = titlesOf(friends.toReversed())
    for (const [user, title] of titles) expect(turned.get(user)).toEqual(title)
  })

  it('teases about a way to play, never about losing', () => {
    const words = [
      ...FIGURE_TITLES.map((rule) => `${rule.title} ${rule.unit}`),
      ...STYLE_TITLES.map((rule) => `${rule.title} ${rule.why}`),
    ]
    for (const text of words)
      expect(text).not.toMatch(/\b(los[es]|lost|loser|weak|worst|bad|slow|poor|victim|died|dead|knocked)/i)
  })
})

describe('the line from a real game', () => {
  const stats = (records: PlayerStats['records']): PlayerStats => ({ ...WIRE.empty, records })
  const record = (key: PlayerStats['records'][number]['key'], value: number) => ({
    key,
    value,
    holder: 'ana',
    game: 'g',
    date: '2026-10-01T00:00:00Z',
  })
  const title = { id: 'hoarder', title: 'Token Hoarder', why: '', record: 'most_tokens' } as const

  it.each([
    [
      'the best of the title first',
      [record('biggest_hit', 21), record('most_tokens', 20)],
      'Made 20 tokens in one game.',
    ],
    ['else the biggest hit', [record('biggest_hit', 21)], 'Once hit for 21.'],
    ['nothing small', [record('biggest_hit', 2)], null],
    ['nothing at all', [], null],
  ])('%s', (_, records, line) => expect(flavourOf(stats(records), title)).toBe(line))
})
