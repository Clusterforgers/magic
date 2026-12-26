/** Goal: a creature that may block several attackers (`BlockerOption.extra`) stays chosen while it may block one more, is sent once for each attacker it blocks, lets go of an attacker clicked again, takes no more than it may, and is sent at the attacker named for it too when it blocks another. */
import { describe, expect, it } from 'vitest'
import type { BlockerOption, BlockOptions, ObjectId } from '@/protocol/generated'
import { creaturesOf, fixtureOf, renderCombat } from '@/test-utils/combatTable'

/** The first of the viewer's two creatures may block `extra` attackers beyond the first; the second blocks one. */
function table(extra: number, over: (attackers: ObjectId[]) => Partial<BlockerOption> = () => ({})) {
  const attackers = creaturesOf(fixtureOf(3), 1).slice(0, 2) as [ObjectId, ObjectId]
  const [a, b] = creaturesOf(fixtureOf(3), 0) as [ObjectId, ObjectId]
  const named = over(attackers)
  const options: BlockOptions = {
    blockers: [
      { object: a, can_block: [...attackers], extra, ...named },
      { object: b, can_block: [...attackers] },
    ],
    ...(named.named === undefined ? {} : { required: [a] }),
  }
  return { ...renderCombat({ DeclareBlockers: options }, { seats: 3 }), a, b, attackers }
}

describe('a creature that may block several attackers', () => {
  it('blocks each attacker clicked and is sent once for each', async () => {
    const t = table(1)
    const [first, second] = t.attackers
    await t.user.click(t.card(t.a))
    expect(t.text()).toMatch(/blocks, 2 at most\. Click it again when done\.$/)
    await t.user.click(t.card(second))
    await t.user.click(t.card(first))
    expect(t.text()).toBe('1 blocker on 2 attackers.')
    await t.user.click(t.button('Confirm blocks'))
    expect(t.answer.mock.calls).toEqual([
      [
        {
          DeclareBlockers: [
            [t.a, second],
            [t.a, first],
          ],
        },
      ],
    ])
  })

  it('lets go of an attacker clicked again and is done when clicked itself', async () => {
    const t = table(1)
    const [first, second] = t.attackers
    await t.user.click(t.card(t.a))
    await t.user.click(t.card(first))
    await t.user.click(t.card(t.a))
    expect(t.text()).toMatch(/^1 blocker on 1 attacker\. Not blocked yet: [^:]+\.$/)
    // Chosen again, it gives the first attacker back and takes the second.
    await t.user.click(t.card(t.a))
    await t.user.click(t.card(first))
    await t.user.click(t.card(second))
    await t.user.click(t.card(t.a))
    await t.user.click(t.button('Confirm blocks'))
    expect(t.answer.mock.calls).toEqual([[{ DeclareBlockers: [[t.a, second]] }]])
  })

  it('blocks beside another blocker of the same attacker', async () => {
    const t = table(1)
    const [first, second] = t.attackers
    await t.user.click(t.card(t.b))
    await t.user.click(t.card(first))
    await t.user.click(t.card(t.a))
    await t.user.click(t.card(first))
    await t.user.click(t.card(second))
    await t.user.click(t.button('Confirm blocks'))
    expect(t.answer.mock.calls).toEqual([
      [
        {
          DeclareBlockers: [
            [t.b, first],
            [t.a, first],
            [t.a, second],
          ],
        },
      ],
    ])
  })

  it('is sent at the attacker named for it beside the one it was put on', async () => {
    const t = table(1, ([, second]) => ({ named: [second as ObjectId] }))
    const [first, second] = t.attackers
    expect(t.notes().get(t.a)).toBe('Must block')
    await t.user.click(t.card(t.a))
    await t.user.click(t.card(first))
    await t.user.click(t.card(t.a))
    await t.user.click(t.button('Confirm blocks'))
    expect(t.answer.mock.calls).toEqual([
      [
        {
          DeclareBlockers: [
            [t.a, first],
            [t.a, second],
          ],
        },
      ],
    ])
  })
})
