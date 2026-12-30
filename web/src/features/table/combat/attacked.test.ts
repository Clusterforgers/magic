// Goal: the seat a phone's strip shows during an attack is the attacked player other than the viewer, the lowest of several, and none before attackers are declared, outside combat or when only the viewer or a permanent is attacked.
import { describe, expect, it } from 'vitest'
import type { AttackTarget, PlayerId } from '@/protocol/generated'
import { buildFixture } from '../dev/fixture'
import { attackedSeat } from './attacked'
import { initialPlayState } from '@/play/store'

const player = (seat: PlayerId): AttackTarget => ({ Player: seat })

describe('the attacked seat', () => {
  it.each<[string, AttackTarget[], boolean, PlayerId | null]>([
    ['another player', [player(3)], true, 3],
    ['the lowest of several', [player(3), player(1)], true, 1],
    ['another player beside the viewer', [player(0), player(2)], true, 2],
    ['only the viewer', [player(0)], true, null],
    ['a permanent', [{ Planeswalker: 7 }], true, null],
    ['nobody yet: attacks are being chosen', [player(3)], false, null],
    ['nobody: no attack', [], true, null],
  ])('%s', (_what, targets, declared, expected) => {
    const { view } = buildFixture({ seats: 4 })
    const [shape] = view.combat.attackers
    if (shape === undefined) throw new Error('the fixture attacks')
    const attackers = targets.map((target, index) => ({ ...shape, object: index + 1, target }))
    const combat = { ...view.combat, attackers, attackers_declared: declared }
    expect(attackedSeat({ ...initialPlayState(), seat: 0, view: { ...view, combat } })).toBe(expected)
  })
})
