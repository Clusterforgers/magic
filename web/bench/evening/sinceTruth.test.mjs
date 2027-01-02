// Goal: a round runs from the turn after the recorded player's own (or their team's) to the first choice of plays in their next, and its truth names what left the table with its cause, what came and went meanwhile, what came, the attacks, the spells with their targets, and the life then and now.
import { describe, expect, it } from 'vitest'
import { roundsOf } from './sinceTruth.mjs'

const player = (life) => ({ life, lost: null })
const PLAYERS = [40, 40, 40, 40].map(player)
const object = (id, name, controller, over = {}) => ({
  id,
  name,
  controller,
  owner: controller,
  zone: 'Battlefield',
  types: ['Creature'],
  power: 2,
  toughness: 2,
  ...over,
})
const turn = (number, active) => ({ TurnBegan: { number, active } })
const frame = (t, message) => ({ t, way: 'in', text: JSON.stringify(message) })
const batch = (t, events, { objects = [], gone = [], players = PLAYERS } = {}) =>
  frame(t, {
    type: 'Events',
    events: events.map((event) => ({ Public: event })),
    objects,
    gone,
    table: { players },
  })
const asked = (t, kind = { Priority: {} }) =>
  frame(t, { type: 'Decision', id: t, decision: { player: 0, kind } })

const BEAR = object(1, 'Bear', 0)
const APE = object(2, 'Ape', 1)
const WRATH = object(9, 'Wrath', 2, { zone: 'Stack', types: ['Sorcery'] })
const start = frame(0, {
  type: 'Snapshot',
  state: { objects: [BEAR, APE], players: PLAYERS, turn: { number: 1, active: 0 } },
})
const played = [
  start,
  asked(1),
  batch(1000, [turn(2, 1), { AttackersDeclared: { player: 1, attackers: [[2, { Player: 0 }]] } }], {
    players: [38, 40, 40, 40].map(player),
  }),
  batch(2000, [turn(3, 2), { SpellCast: { player: 2, object: 9 } }], {
    objects: [{ ...WRATH, targets: [[{ Player: 1 }], [{ Object: { id: 1, counter: 0 } }]] }],
    players: [38, 40, 40, 40].map(player),
  }),
  batch(3000, [{ ResolutionBegan: { object: 9 } }, { CreatureDied: { object: 1, cause: 'LethalDamage' } }], {
    gone: [1, 9],
    objects: [object(5, 'Elf', 2)],
    players: [38, 40, 40, 40].map(player),
  }),
  batch(4000, [turn(5, 0)], { players: [38, 40, 40, 40].map(player) }),
  asked(5000, { YesNo: { source: 2 } }),
  asked(6000),
]
const game = { id: 'game', kind: 'commander', from: 0 }

describe('roundsOf', () => {
  it('tells one round from the turn after theirs to their next choice of plays', () => {
    const rounds = roundsOf(game, played)
    expect(rounds).toHaveLength(1)
    const [{ id, from, at, truth }] = rounds
    expect([id, from, at]).toEqual(['game-5', 1000, 6000])
    expect(truth.left).toEqual(["Ana's Bear (died: Wrath)"])
    expect(truth.came).toEqual(["Cy's Elf (2/2)"])
    expect(truth.attacks).toEqual(['Bo attacked Ana with Ape'])
    expect(truth.life[0]).toBe('Ana 40 to 38')
    expect(truth.deeds).toContain('Cy cast Wrath at Bo, Bear')
  })

  it.each([
    ['the turn of a partner', [start, batch(1000, [turn(2, 2)]), asked(2000)]],
    ['a round that is not over', played.slice(0, 5)],
  ])('has none of %s', (_what, frames) => {
    expect(roundsOf({ ...game, kind: 'giant' }, frames)).toEqual([])
  })
})
