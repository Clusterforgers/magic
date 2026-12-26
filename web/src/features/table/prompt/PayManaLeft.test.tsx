/** Goal: in every home of a payment (the panel, the dock beside a folded panel, a phone's sheet) the player reads before Confirm what a doubled land leaves in the pool and which permanents made the cost another than the printed one; a payment that leaves nothing at its printed cost says neither. */
import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { ManaCost, ManaOption } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'

const HOMES = [
  ['the full dock', { width: 1600, height: 1000 }],
  ['the short dock', { width: 1100, height: 800 }],
  ['a phone', { width: 390, height: 844 }],
] as const

const TAX = {
  effect: 'Costs {1} more',
  source: 'Thalia, Guardian of Thraben',
  count: 1,
  sources: [],
  duration: null,
}

/** `?prompt=pay-sources` where one source alone pays `cost`, for a spell that `taxed` says costs more; what the table says. */
function said(
  viewport: { width: number; height: number },
  cost: ManaCost,
  count: number,
  taxed: boolean,
): string {
  const game = fixtureGame({ seats: 2, board: 'duel', prompt: 'pay-sources' })
  const { store } = game.session
  const state = store.getState()
  const pending = must(state.pending)
  if (!('PayMana' in pending.decision.kind)) throw new Error('pay-sources is not a payment')
  const options = pending.decision.kind.PayMana
  const from = must(options.sources[0]).source
  const source: ManaOption = { source: from, produces: 'Green', count }
  const spell = must(state.objectsById[options.spell])
  store.setState({
    objectsById: {
      ...state.objectsById,
      [spell.id]: { ...spell, modifiers: taxed ? [TAX as never] : [] },
    },
    pending: {
      ...pending,
      decision: {
        ...pending.decision,
        kind: {
          PayMana: {
            ...options,
            cost,
            pool: { counts: [0, 0, 0, 0, 0, 0] },
            sources: [source],
            proposal: { taps: [from], life: 0, pool: [] },
          },
        },
      },
    },
  })
  render(
    <GameContext value={game}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  return ['pay-left', 'pay-cost-why', 'pay-aside']
    .map((slot) => {
      const line = document.querySelector(`[data-slot="${slot}"]`)
      return line?.getAttribute('title') ?? line?.textContent ?? ''
    })
    .join(' ')
}

describe.each(HOMES)('a payment in %s', (_name, viewport) => {
  it.each<[string, ManaCost, number, boolean, RegExp[], RegExp[]]>([
    ['a doubled land for one mana', [{ Colored: 'Green' }], 2, false, [/1 .*stays in your pool/], [/costs/]],
    [
      'a cost raised by another permanent',
      [{ Generic: 1 }, { Colored: 'Green' }],
      2,
      true,
      [/Thalia, Guardian of Thraben: costs/],
      [/in your pool/],
    ],
    ['the printed cost, paid exactly', [{ Colored: 'Green' }], 1, false, [], [/in your pool/, /costs/]],
  ])('says what is special of %s', (_what, cost, count, taxed, has, lacks) => {
    const words = said(viewport, cost, count, taxed)
    for (const part of has) expect(words).toMatch(part)
    for (const part of lacks) expect(words).not.toMatch(part)
  })
})
