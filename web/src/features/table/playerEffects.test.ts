// Goal: a campaign seat says whether it is a Spirit, which boss phase by round it is in and the hero it eyes; every effect the server can name on a player has a short label, a sentence that names the player and a tone, each once per seat; the emblems of a seat's command zone come first and say their rules; what a card does to several players for a while is one sentence where they share it; and a tile names first what stops its seat most, then what stops the others.
import { describe, expect, it } from 'vitest'
import type { ObjectView, PlayerEffect, PlayerView } from '@/protocol/generated'
import { card } from '@/test-utils/cards'
import {
  campaignFacts,
  effectFacts,
  emblemFacts,
  lastingDetails,
  seatEffects,
  tileEffects,
} from './playerEffects'

const EVERY: PlayerEffect[] = [
  'CantLose',
  'LifeSpared',
  'CantWin',
  'CantCastSpells',
  'CantGainLife',
  'LifeCantChange',
  'CantLoseLife',
  'NoLifeLossFromDamage',
  { LifeFloor: 1 },
  'CantDraw',
  'SkipsDrawStep',
  'CantSearch',
  'SkipsExtraTurns',
  'NoMaxHandSize',
  { MaxHandSize: 4 },
  { ExtraLandPlays: 2 },
  'HandRevealed',
  'TopRevealed',
  'LooksAtTop',
  'TopSeenByAnother',
  {
    CostColorsDrawn: [
      ['Red', 'Green'],
      ['Green', 'Red'],
    ],
  },
  { Keyword: 'Hexproof' },
]

const player = (over: Partial<PlayerView>): PlayerView =>
  ({ seat: 1, command: { count: 0, cards: [] }, ...over }) as PlayerView

describe('effectFacts', () => {
  it.each(EVERY.map((effect) => [JSON.stringify(effect), effect] as const))(
    'words %s with a label and a sentence about the player',
    (_, effect) => {
      const facts = effectFacts(effect, 'Bo')
      expect(facts.label).not.toBe('')
      expect(facts.detail).toContain('Bo')
      expect(['help', 'hinder', 'neutral']).toContain(facts.tone)
    },
  )

  it('gives every effect its own key', () => {
    const keys = EVERY.map((effect) => effectFacts(effect, 'Bo').key)
    expect(new Set(keys).size).toBe(keys.length)
  })

  it.each([
    [{ ExtraLandPlays: 1 }, '+1 land'],
    [{ ExtraLandPlays: 2 }, '+2 lands'],
    [{ MaxHandSize: 4 }, 'Hand max 4'],
    [{ Keyword: 'Hexproof' }, 'Hexproof'],
    ['CantLose', "Can't lose"],
  ] as const)('labels %j as %s', (effect, label) => {
    expect(effectFacts(effect, 'Bo').label).toBe(label)
  })

  it("words the colours a seat's costs stand for this round, each once", () => {
    const effect: PlayerEffect = {
      CostColorsDrawn: [
        ['White', 'Blue'],
        ['Blue', 'Black'],
        ['Black', 'White'],
      ],
    }
    const facts = effectFacts(effect, 'Bo')
    expect(facts.label).toBe('Costs: white is blue, blue is black, black is white')
    expect(facts.colors).toHaveLength(3)
  })
})

describe('emblemFacts and seatEffects', () => {
  const emblem: ObjectView = {
    ...card({ id: 70, owner: 1, controller: 1, zone: { Command: 1 }, permanent: null, name: 'Emblem' }),
    kind: 'Emblem',
    abilities: [],
  }
  const commander = card({ id: 71, owner: 1, controller: 1, zone: { Command: 1 }, permanent: null })
  const objects = { 70: emblem, 71: commander }

  it('lists the emblems of the command zone and not its other cards', () => {
    const seat = player({ command: { count: 2, cards: [71, 70] } })
    const facts = emblemFacts(seat, objects, 'Bo')
    expect(facts.map((fact) => fact.object)).toEqual([70])
    expect(facts[0]?.detail).toBe('Bo has an emblem.')
  })

  it('puts the rules before the emblems, so what hinders a player is not cut off', () => {
    const seat = player({ command: { count: 1, cards: [70] }, effects: ['CantLose'] })
    const all = seatEffects(seat, objects, 'Bo')
    expect(all.map((fact) => fact.key)).toEqual(['CantLose', 'Emblem:70'])
  })

  it('has nothing for a seat without effects', () => {
    expect(seatEffects(player({}), objects, 'Bo')).toEqual([])
  })
})

describe('campaignFacts', () => {
  const phase = (name: string, round: number, begun: boolean) => ({ name, text: '', round, begun })
  it.each([
    [0, 'Before Phase 1', 'enters Rage at the end of round 8'],
    [1, 'Phase 1 of 2', 'enters Storm at the end of round 14'],
    [2, 'Phase 2 of 2', 'last phase'],
  ])('a boss with %i phases begun says where it stands', (begun, label, detail) => {
    const round_phases = [phase('Rage', 8, begun >= 1), phase('Storm', 14, begun >= 2)]
    const [fact] = campaignFacts(
      player({ boss: { phases: ['Rage', 'Storm'], begun, round_phases } }),
      'Grimgut',
    )
    expect(fact?.label).toBe(label)
    expect(fact?.detail).toContain(detail)
  })

  it('a seat with no phases by round shows no phase', () => {
    expect(campaignFacts(player({ boss: { phases: [], begun: 0 } }), 'Grimgut')).toEqual([])
  })

  it('a seat of the boss side names the hero it eyes', () => {
    const facts = campaignFacts(player({ eyes: 2 }), 'The Warden', (seat) => (seat === 2 ? 'Ann' : 'Bo'))
    expect(facts.map((f) => f.label)).toEqual(['Eyes Ann'])
    expect(facts[0]?.detail).toContain('The Warden eyes Ann')
  })

  it('a Spirit says so, and an ordinary seat has no campaign facts', () => {
    expect(campaignFacts(player({ spirit: true }), 'Bo').map((f) => f.label)).toEqual(['Spirit'])
    expect(campaignFacts(player({}), 'Bo')).toEqual([])
  })
})

describe('what a card does to the players for a while', () => {
  const names = ['Ana', 'Bo', 'Cy']
  const seat = (at: number, effects: readonly PlayerEffect[], duration?: string): PlayerView =>
    ({
      seat: at,
      sources: effects.map((effect) => ({
        effect,
        source: 'Silence',
        ...(duration === undefined ? {} : { duration }),
      })),
    }) as unknown as PlayerView
  const END = 'until end of turn'

  it.each<[string, PlayerView[], string[]]>([
    ['one player', [seat(1, ['CantCastSpells'], END)], ["Bo can't cast spells."]],
    [
      'several players alike',
      [0, 1, 2].map((at) => seat(at, ['CantCastSpells'], END)),
      ["Ana, Bo and Cy can't cast spells."],
    ],
    [
      'what differs, each on its own',
      [seat(0, ['CantGainLife'], END), seat(1, ['CantGainLife', 'SkipsDrawStep'], END)],
      ["Ana and Bo can't gain life.", 'Bo skips their draw step.'],
    ],
    ['an effect without an end, which a chip says', [seat(1, ['CantCastSpells'])], []],
    ['nobody', [], []],
  ])('is said of %s', (_, players, lines) => {
    expect(lastingDetails('Silence', players, (at) => names[at] ?? '')).toEqual(lines)
  })
})

describe('tileEffects', () => {
  it.each<[PlayerEffect[], string]>([
    [[{ ExtraLandPlays: 1 }, 'CantGainLife', 'CantCastSpells'], 'CantCastSpells'],
    [['NoMaxHandSize', { Keyword: 'Hexproof' }, 'SkipsDrawStep'], 'SkipsDrawStep'],
    [['NoMaxHandSize', { Keyword: 'Hexproof' }], 'Keyword:Hexproof'],
    [[{ Keyword: 'Hexproof' }, 'CantLose'], 'CantLose'],
    [['LooksAtTop', 'NoMaxHandSize'], 'LooksAtTop'],
  ])('of %j names %s first and keeps every one', (effects, first) => {
    const facts = effects.map((effect) => effectFacts(effect, 'Bo'))
    const told = tileEffects(facts)
    expect(told[0]?.key).toBe(first)
    expect(new Set(told)).toEqual(new Set(facts))
  })
})
