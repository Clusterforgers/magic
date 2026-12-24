// Goal: over any question of an announcement the steps taken stand as chips in order, a press on one answers `Back` with its place, Backspace goes back one step (never from a field or with a modifier), one with no way back is no button, and a question without steps draws none and leaves Backspace alone.
import { screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { Answer, AnnouncedStep } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'

const NUMBER: AnnouncedStep = { back: 0, chose: { X: 3 } }
const TARGET: AnnouncedStep = { back: 1, chose: { Targets: [{ Player: 1 }] } }
const CLOSED: AnnouncedStep = { chose: { X: 3 } }

function renderSteps(steps: AnnouncedStep[] | undefined) {
  const answer = vi.fn((_answer: Answer) => true)
  const table = renderTable({
    session: { answer },
    state: (state) => ({
      ...state,
      pending: {
        id: 4,
        decision: {
          player: 0,
          kind: {
            ChooseOption: { source: 1, options: [{ Label: 'One' }, { Label: 'Two' }], can_cancel: true },
          },
        },
        asking: { source: 1, name: 'Fireball', ...(steps === undefined ? {} : { steps }) },
      },
    }),
  })
  return { ...table, answer }
}

describe('the chips of an announcement', () => {
  it.each([
    [0, 'X = 3. Choose again.'],
    [1, '→ '],
  ] as const)('chip %i goes back to its step', async (place, words) => {
    const { answer, user } = renderSteps([NUMBER, TARGET])
    const chips = within(must(screen.getAllByRole('list', { name: 'Chosen so far' })[0])).getAllByRole(
      'button',
    )
    expect(chips).toHaveLength(2)
    expect(must(chips[place]).getAttribute('aria-label')).toContain(words)
    await user.click(must(chips[place]))
    expect(answer.mock.calls).toEqual([[{ Back: place }]])
  })

  it('Backspace goes back to the last step', async () => {
    const { answer, user } = renderSteps([NUMBER, TARGET])
    await user.keyboard('{Shift>}{Backspace}{/Shift}')
    expect(answer).not.toHaveBeenCalled()
    await user.keyboard('{Backspace}')
    expect(answer.mock.calls).toEqual([[{ Back: 1 }]])
  })

  it.each([
    ['no steps sent', undefined],
    ['no step taken', []],
  ] as [string, AnnouncedStep[] | undefined][])('draws nothing with %s', async (_name, steps) => {
    const { answer, user } = renderSteps(steps)
    expect(screen.queryByRole('list', { name: 'Chosen so far' })).toBeNull()
    await user.keyboard('{Backspace}')
    expect(answer).not.toHaveBeenCalled()
  })

  it('a step with no way back stays in sight and takes no press', async () => {
    const { answer, user } = renderSteps([CLOSED])
    const list = within(must(screen.getAllByRole('list', { name: 'Chosen so far' })[0]))
    expect(list.queryByRole('button')).toBeNull()
    await user.click(list.getByText('X = 3'))
    await user.keyboard('{Backspace}')
    expect(answer).not.toHaveBeenCalled()
  })
})
