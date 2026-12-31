// Goal: before the code that loads behind the table is in, a payment and a question of targets stand in their home in every window with their buttons, and a batch brings no turn cue and no error; once the code is in, the log and the stack's list stand in their tabs and the next batch brings its cue.
import { act, render } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { must } from '@/test-utils/batches'
import { cueDom, renderCueTable } from '@/test-utils/cueTable'
import { passTurn } from '@/test-utils/turnEvents'
import { fixtureGame } from './dev/devGame'
import { GameTable } from './GameTable'
import { TableOptionsContext } from './tableOptions'

type Parts = typeof import('./laterParts')

/** The code behind the table, on its way until `arrive`. */
const line = vi.hoisted(() => ({
  parts: null as unknown,
  arrive: (_parts: unknown): void => undefined,
  coming: null as Promise<unknown> | null,
}))
vi.mock('@/test-utils/laterCode', () => ({
  partsNow: () => line.parts,
  loadParts: () => line.coming,
}))

beforeEach(() => {
  line.parts = null
  line.coming = new Promise((resolve) => {
    line.arrive = (parts) => {
      line.parts = parts
      resolve(parts)
    }
  })
})
afterEach(() => vi.unstubAllGlobals())

/** Lets the code in. */
async function arrive(): Promise<void> {
  const parts: Parts = await import('./laterParts')
  await act(async () => {
    line.arrive(parts)
    await line.coming
  })
}

const WINDOWS: Array<[string, { width: number; height: number }]> = [
  ['a wide window', { width: 1400, height: 900 }],
  ['a rail', { width: 1100, height: 800 }],
  ['a phone', { width: 390, height: 844 }],
]

/** What each tab of the side panel holds. */
const TAB_BODY: Readonly<Record<string, string>> = {
  Log: '[role="log"]',
  Chat: '[role="log"]',
  Stack: 'section[aria-label="Stack"]',
}

/** The table of the dev prompt `prompt` in a window. */
function owe(prompt: string, viewport: { width: number; height: number }) {
  return render(
    <GameContext value={fixtureGame({ seats: 2, board: 'duel', prompt })}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
}

describe('before the code behind the table is in', () => {
  describe.each(WINDOWS)('in %s', (_window, viewport) => {
    it.each(['pay', 'targets'])('%s stands with its words and buttons', (prompt) => {
      const { container } = owe(prompt, viewport)
      const actions = must(container.querySelector<HTMLElement>('[data-slot="prompt-actions"]'))
      expect(container.querySelector('[data-slot="prompt-text"]')?.textContent).not.toBe('')
      expect(actions.querySelectorAll('button').length).toBeGreaterThan(0)
    })
  })

  // One test: a part that came once stays for the page.
  it('the tabs of the side panel are empty and fill once it came', async () => {
    const { container, getAllByRole } = owe('priority', { width: 1400, height: 900 })
    const user = userEvent.setup()
    const shown = async (tab: string): Promise<boolean> => {
      await user.click(must(getAllByRole('tab').find((one) => one.textContent.startsWith(tab))))
      const panel = must(container.querySelector<HTMLElement>('[data-slot="tabs-content"]'))
      return panel.querySelector(`${TAB_BODY[tab]}`) !== null
    }
    for (const tab of Object.keys(TAB_BODY)) expect(await shown(tab), tab).toBe(false)
    await arrive()
    for (const tab of Object.keys(TAB_BODY)) expect(await shown(tab), tab).toBe(true)
  })

  it('a batch brings no cue, and the next one after the code came brings its own', async () => {
    const table = renderCueTable()
    table.deliver(passTurn(7, 1), { number: 7, active: 1, step: 'Main1' })
    expect(cueDom().ticker).toBeNull()
    await arrive()
    table.deliver(passTurn(8, 0), { number: 8, active: 0, step: 'Main1' })
    expect(cueDom().ticker).toBe('You draw a card')
  })
})
