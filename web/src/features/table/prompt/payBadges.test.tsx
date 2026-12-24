// Goal: a payment opens laid out: the sources it proposes draw dashed and turned with "pays U" on the board, and a change by hand takes those marks away; `paysWords` names what a source pays.
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { ManaOption } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'
import { paysWords } from './payText'

function table() {
  const game = fixtureGame({ seats: 2, prompt: 'pay-sources' })
  render(
    <GameContext value={game}>
      <TableOptionsContext value={{ viewport: TEST_VIEWPORT }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  return userEvent.setup()
}

const marks = (): string => document.querySelector('[data-slot="ask-marks"]')?.textContent ?? ''

describe('the proposed payment on the board', () => {
  it('marks the sources of the payment it opens with, dashed and turned with what they pay, until it is changed by hand', async () => {
    const user = table()
    expect(marks()).toMatch(/content:'pays [WUBRGC]+'/)
    expect(marks()).toContain('dashed')
    expect(marks()).toContain('rotate:-4deg')
    await user.click(must(screen.getAllByRole('button', { name: 'Clear, to pay by hand' })[0]))
    expect(marks()).not.toContain('pays ')
  })
})

describe('paysWords', () => {
  const option = (produces: ManaOption['produces'], count?: number): ManaOption =>
    ({ source: { object: 1, ability: 0 }, produces, ...(count === undefined ? {} : { count }) }) as ManaOption
  it.each([
    ['Blue', undefined, 'pays U'],
    ['Green', 2, 'pays GG'],
    ['Colorless', 1, 'pays C'],
  ] as const)('names %s ×%s as %s', (produces, count, words) => {
    expect(paysWords(option(produces, count))).toBe(words)
  })
  it.each(['sacrifice', 'exile'] as const)('says that a source is used up by a %s', (how) => {
    expect(paysWords({ ...option('Green'), [how]: true })).toBe('used up, pays G')
  })
})
