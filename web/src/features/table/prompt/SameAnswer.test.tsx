/** Goal: a question that equal triggers ask one after the other has one more line, "All N the same" and "One by one", whatever kind it is and however many ask; for a yes or no, an option or a mode the answer stands for all until the player says otherwise, for targets for the one that asks; the choice holds for the rest of the group and for no other; a question that stands alone has no such line and is answered as ever. */
import { screen } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import type { AskingView, DecisionKind } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'
import { forgetChoice } from './sameAnswer'

const source = must(creaturesOf(fixtureOf(2), 0)[0])
const yesNo: DecisionKind = { YesNo: { source, text: 'Gain 1 life?' } }
const option: DecisionKind = {
  ChooseOption: { source, options: [{ Color: 'White' }, { Color: 'Blue' }], text: 'Choose a color' },
}
const target: DecisionKind = {
  ChooseTargets: { source, spec: 0, legal: [{ Player: 0 }, { Player: 1 }], min: 1, max: 1, triggered: true },
} as DecisionKind
const asked = (same: number | undefined, text = 'You may gain 1 life.'): AskingView => ({
  name: 'Shrine',
  text,
  ...(same === undefined ? {} : { same }),
})
const all = (count: number) => screen.getByRole('radio', { name: `All ${count} the same` })
const each = () => screen.getByRole('radio', { name: 'One by one' })

beforeEach(forgetChoice)

describe('a question of equal triggers', () => {
  it.each([2, 5, 27])('is answered for all %i with one press', async (count) => {
    const { user, answer } = renderDecision(yesNo, { asking: asked(count) })
    expect(all(count)).toHaveAttribute('aria-checked', 'true')
    await user.keyboard('y')
    expect(answer.mock.calls).toEqual([[{ YesNo: true }, true]])
  })

  it('is answered for all of an option too', async () => {
    const { user, answer } = renderDecision(option, { asking: asked(3) })
    await user.keyboard('2')
    expect(answer.mock.calls).toEqual([[{ ChooseOption: 1 }, true]])
  })

  it.each([yesNo, option])(
    'is answered one by one when the player says so, until the group is done',
    async (kind) => {
      const first = renderDecision(kind, { asking: asked(3) })
      await first.user.click(each())
      await first.user.keyboard('yn1')
      expect(must(first.answer.mock.calls[0])).toHaveLength(1)
      first.unmount()
      const next = renderDecision(kind, { asking: asked(2) })
      expect(each()).toHaveAttribute('aria-checked', 'true')
      next.unmount()
      renderDecision(kind, { asking: asked(2, 'Another rule.') })
      expect(all(2)).toHaveAttribute('aria-checked', 'true')
    },
  )

  it('takes a target for the one that asks until the player says all', async () => {
    const { user, answer, button } = renderDecision(target, { asking: asked(15) })
    expect(each()).toHaveAttribute('aria-checked', 'true')
    each().focus()
    await user.keyboard('{ArrowLeft}')
    expect(all(15)).toHaveFocus()
    expect(all(15)).toHaveAttribute('aria-checked', 'true')
    await user.click(button('Bo'))
    expect(answer.mock.calls).toEqual([[{ ChooseTargets: { Targets: [{ Player: 1 }] } }, true]])
  })
})

it('a question that stands alone has no such line', async () => {
  const { user, answer } = renderDecision(yesNo, { asking: asked(undefined) })
  expect(screen.queryByRole('radiogroup')).toBeNull()
  await user.keyboard('n')
  expect(answer.mock.calls).toEqual([[{ YesNo: false }]])
})
