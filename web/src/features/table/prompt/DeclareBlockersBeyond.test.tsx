//! Goal: an attacker aimed at the viewer that none of their creatures may block says so on its card, whichever of the attackers it is; one that can be blocked or attacks somebody else says nothing.
import { act } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ObjectId } from '@/protocol/generated'
import { creaturesOf, fixtureOf, renderCombat } from '@/test-utils/combatTable'

const WORDS = 'No block'

describe('an attacker that no creature of the viewer can block', () => {
  it.each([
    ['the second of two', [true, false], 0, [1]],
    ['the first of two', [false, true], 0, [0]],
    ['none of two', [true, true], 0, []],
    ['one that attacks another player', [true, false], 1, []],
  ] as const)('%s', (_, blockable, target, marked) => {
    const attackers = creaturesOf(fixtureOf(2), 1).slice(0, 2)
    const blockers = creaturesOf(fixtureOf(2), 0).slice(0, 2)
    const can = attackers.filter((_id, at) => blockable[at])
    const table = renderCombat(
      { DeclareBlockers: { blockers: blockers.map((object) => ({ object, can_block: can })) } },
      { seats: 2 },
    )
    act(() =>
      table.store.setState((state) => {
        if (state.view === null) return state
        const shape = { target: { Player: target }, blocked: false, blockers: [] as ObjectId[] }
        const combat = {
          ...state.view.combat,
          attackers_declared: true,
          attackers: attackers.map((object) => ({ ...shape, object })),
        }
        return { view: { ...state.view, combat } }
      }),
    )
    expect(attackers.flatMap((id, at) => (table.notes().get(id) === WORDS ? [at] : []))).toEqual(marked)
  })
})
