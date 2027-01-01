/** Goal: the recap names, for any seat and mode, what now threatens the viewer by adding up what stands on the table, what the round cost them and by whom, who is out, who lost how much to what, who attacked whom and what came; its few words keep one form for one loss or twenty, and a round without news says nothing. */
import { describe, expect, it } from 'vitest'
import type { EventNames } from './eventText'
import { NO_ROUND } from '@/play/round'
import type { Gone, Round } from '@/play/round'
import type { ObjectView, PlayerView, StateView, Teams } from '@/protocol/generated'
import { card } from '@/test-utils/cards'
import { newOf, recapOf, threatsOf } from './recap'
import type { RecapItem, RecapOptions } from './recap'

const SEATS = ['Ann', 'Bo', 'Cy', 'Di']
const names: EventNames = { seat: (seat) => SEATS[seat] ?? '?', card: () => 'a card' }
const said = (items: readonly RecapItem[]): string[] => items.map(({ who, text }) => `${who}: ${text}`)

const WRATH = { seat: 3, card: 'Wrath, the Long Name' }
const ATTACK = { seat: 1, card: null }
let next = 100
const gone = (seat: number, name: string, over: Partial<Gone> = {}): Gone => ({
  id: (next += 1),
  name,
  seat,
  owner: seat,
  creature: true,
  why: WRATH,
  to: 'away',
  ...over,
})
const round = (over: Partial<Round>): Round => ({ ...NO_ROUND, ...over })
const recap = (over: Partial<Round>, options: Partial<RecapOptions> = {}): string[] =>
  said(recapOf(round(over), names, { viewer: 0, brief: true, ...options }))

describe('the few words of a round', () => {
  it.each<[string, Partial<Round>, string[]]>([
    ['nothing', {}, []],
    [
      'an attack at the viewer',
      {
        attacks: [
          { seat: 1, id: 1, card: 'Ape', at: 0 },
          { seat: 1, id: 2, card: 'Bat', at: 2 },
          { seat: 2, id: 3, card: 'Cat', at: 1 },
        ],
        life: [
          { seat: 0, amount: -4, why: ATTACK },
          { seat: 2, amount: -9, why: ATTACK },
        ],
      },
      ["Ann: −4 life (Bo's attack)", 'Attacks: Bo → Ann, Cy; Cy → Bo'],
    ],
    ['one loss of another', { gone: [gone(1, 'Ape')] }, ["Di's Wrath: Bo lost Ape"]],
    [
      'the loss of the viewer, and of nobody else',
      { gone: [gone(0, 'Ape'), gone(0, 'Bat', { to: 'hand' })] },
      ["Ann: lost Ape (Di's Wrath); back in hand: Bat (Di's Wrath)"],
    ],
    [
      'a wipe, in numbers and its commanders',
      {
        gone: [
          ...Array.from({ length: 12 }, () => gone(1, 'Goblin')),
          gone(2, 'Hakbal of the Surging Soul', { commander: true }),
          gone(2, 'Fish'),
          gone(0, 'Ape'),
        ],
      },
      ["Ann: lost Ape (Di's Wrath)", "Di's Wrath: Bo lost 12, Cy lost 2 (Hakbal)"],
    ],
    [
      'what was given up as a price, by nobody',
      {
        gone: [
          gone(1, 'Goblin', { to: 'sacrificed', why: null }),
          gone(0, 'Ape', { to: 'sacrificed', why: null }),
        ],
      },
      ['Bo: sacrificed Goblin'],
    ],
    [
      'a Treasure spent',
      { gone: [gone(1, 'Treasure', { to: 'sacrificed', why: null, creature: false })] },
      [],
    ],
    [
      'a player who went out with their board',
      { out: [{ seat: 2, reason: 'Conceded' }], gone: [gone(2, 'Fish')] },
      ['Cy: out (Conceded)'],
    ],
    ['life won', { life: [{ seat: 0, amount: 3, why: WRATH }] }, ["Ann: +3 life (Di's Wrath)"]],
    [
      'life that came and went',
      {
        life: [
          { seat: 0, amount: 3, why: WRATH },
          { seat: 0, amount: -3, why: ATTACK },
        ],
      },
      [],
    ],
    ['cards milled', { milled: [0, 0, 1] }, ['Ann: 2 cards milled']],
    ['a loss of nobody known', { gone: [gone(1, 'Ape', { seat: undefined })] }, ["Di's Wrath: Ape gone"]],
    ['a spell alone', { casts: [{ seat: 1, id: 1, card: 'Opt' }] }, []],
  ])('%s', (_what, over, words) => {
    expect(recap(over)).toEqual(words)
  })

  it.each<[string, Partial<Round>, string[]]>([
    ['a quiet round', {}, ['Attacks, losses: none']],
    ['a round without an attack', { gone: [gone(1, 'Ape')] }, ["Di's Wrath: Bo lost Ape", 'Attacks: none']],
    [
      'a round without a loss',
      { attacks: [{ seat: 1, id: 1, card: 'Ape', at: 2 }] },
      ['Attacks: Bo → Cy', 'Losses: none'],
    ],
  ])('says of %s what did not happen', (_what, over, words) => {
    expect(recap({ active: 1, ...over })).toEqual(words)
    expect(recap({ active: 1, ...over }, { brief: false }).join()).not.toContain('none')
  })

  it('counts the life a team shares and tells a partner’s losses as theirs', () => {
    const over = { life: [{ seat: 1, amount: -5, why: { seat: 2, card: null } }], gone: [gone(1, 'Ape')] }
    expect(recap(over, { sharesLife: (seat) => seat < 2 })).toEqual([
      "Ann: −5 life (Cy's attack)",
      "Di's Wrath: Bo lost Ape",
    ])
  })

  it('names in the log what the few words count', () => {
    const over = {
      casts: [{ seat: 3, id: 1, card: 'Wrath, the Long Name' }],
      gone: ['Ape', 'Bat', 'Cat', 'Dog', 'Elk', 'Fox'].map((name) => gone(1, name)),
    }
    expect(recap(over, { brief: false })).toEqual([
      "Di's Wrath, the Long Name: Bo lost Ape, Bat, Cat and 3 more",
      'Di: cast Wrath, the Long Name',
    ])
  })
})

const player = (seat: number, over: Partial<PlayerView> = {}): PlayerView =>
  ({ seat, life: 40, lost: null, ...over }) as PlayerView
const creature = (
  id: number,
  controller: number,
  power: number,
  over: Partial<ObjectView> = {},
): ObjectView =>
  card({ id, controller, owner: controller, name: `Beast ${id}`, power, toughness: 1, ...over })
const by = (objects: readonly ObjectView[]) => Object.fromEntries(objects.map((one) => [one.id, one]))
const view = (players: readonly PlayerView[], teams?: Teams): StateView =>
  ({ players, ...(teams === undefined ? {} : { house_rules: { teams } }) }) as unknown as StateView
const four = (life: number, over: Partial<PlayerView> = {}) => [
  player(0, { life, ...over }),
  player(1),
  player(2),
  player(3),
]

describe('what threatens the viewer', () => {
  const threats = (players: readonly PlayerView[], objects: readonly ObjectView[], teams?: Teams): string[] =>
    said(threatsOf(view(players, teams), by(objects), names, 0))

  it.each<[string, number, ObjectView[], string[]]>([
    ['less than half the life', 20, [creature(1, 1, 9)], ['Most power: Bo 9']],
    [
      'half the life',
      20,
      [creature(1, 1, 4), creature(2, 1, 6)],
      ["Bo's creatures: 10 power, Ann has 20 life"],
    ],
    [
      'two sides, the stronger first, and no third',
      6,
      [creature(1, 1, 4), creature(2, 2, 9), creature(3, 3, 3)],
      ["Cy's creatures: 9 power, Ann has 6 life", "Bo's creatures: 4 power"],
    ],
    ['a wall', 6, [creature(1, 1, 9, { keywords: ['Defender'] })], ['Most power: none']],
    ['what is no creature', 6, [creature(1, 1, 9, { types: ['Artifact'] })], ['Most power: none']],
    ['what is not on the table', 6, [creature(1, 1, 9, { zone: 'Exile' })], ['Most power: none']],
    ['creatures of their own', 6, [creature(1, 0, 9)], ['Most power: none']],
  ])('%s', (_what, life, objects, words) => {
    expect(threats(four(life), objects)).toEqual(words)
  })

  it('adds up a team that attacks together, and leaves the partner out', () => {
    const giant: Teams = { mode: 'two_headed_giant', seats: [0, 1, 0, 1] }
    const objects = [creature(1, 1, 9), creature(2, 3, 9), creature(3, 2, 30)]
    expect(threats(four(30), objects, giant)).toEqual(["Bo and Di's creatures: 18 power, Ann has 30 life"])
  })

  it('says of a team that is not that strong that its power is counted together', () => {
    const giant: Teams = { mode: 'two_headed_giant', seats: [0, 1, 0, 1] }
    expect(threats(four(30), [creature(1, 1, 5), creature(2, 3, 7)], giant)).toEqual([
      'Most power: Bo and Di 12 together',
    ])
  })

  it.each([
    [14, 6, ['Most power: Bo 6']],
    [15, 6, ["Bo's Hakbal: 15 of 21 commander damage, 6 power"]],
  ])('a commander with %i damage dealt and %i power', (damage, power, words) => {
    const dealt = [{ commander: 1, name: 'Hakbal of the Surging Soul', damage }]
    expect(threats(four(40, { commander_damage: dealt }), [creature(1, 1, power)])).toEqual(words)
  })

  it('is nobody who is out, and nothing to one who is out', () => {
    const [own, ...others] = four(5)
    const out = others.map((one) => ({ ...one, lost: 'Conceded' as const }))
    expect(threats([own as PlayerView, ...out], [creature(1, 1, 9)])).toEqual([])
    expect(threats([player(0, { lost: 'Conceded' }), ...others], [creature(1, 1, 99)])).toEqual([])
  })
})

describe('what came', () => {
  const came = (objects: readonly ObjectView[]): string[] =>
    said(newOf(view(four(40)), by(objects), names, 0, () => true))

  it.each<[string, ObjectView[], string[]]>([
    ['nothing', [], []],
    ['only their own', [creature(1, 0, 3)], []],
    [
      'the weightiest first, equal ones counted and the rest a number',
      [
        creature(1, 1, 1, { name: 'Goblin' }),
        creature(2, 1, 1, { name: 'Goblin' }),
        creature(3, 1, 7, { name: 'Ogre, the Big' }),
        creature(4, 2, 0, { name: 'Ring', types: ['Artifact'] }),
        creature(5, 2, 0, { name: 'Jace', types: ['Planeswalker'] }),
        creature(6, 3, 0, { name: 'Map', types: ['Artifact'] }),
      ],
      ["New: Cy's Jace and Ring, Bo's Ogre and Goblin ×2 and 1 more"],
    ],
  ])('%s', (_what, objects, words) => {
    expect(came(objects)).toEqual(words)
  })
})
