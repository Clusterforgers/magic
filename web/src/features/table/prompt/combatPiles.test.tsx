/** Goal: equal tokens stay one pile while attackers and blockers are declared, at every number: one press sends or calls back the whole pile, a press on a defender moves the pile just sent, the count and Split share them out and every share can be reached, a limit on attackers holds, and nothing is sent before Confirm; in a block a pile gives one creature at a time, the ones that block and are blocked stand apart, and the sentence counts what is still unblocked. */
import { describe, expect, it } from 'vitest'
import type { AttackTarget, ObjectId } from '@/protocol/generated'
import type { Fixture } from '@/features/table/dev/fixture'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderCombat } from '@/test-utils/combatTable'

const FIRST = 9000
const DEFENDERS: AttackTarget[] = [{ Player: 1 }, { Player: 2 }, { Player: 3 }]

/** The table with `count` equal Goblin tokens more under `seat`, and their ids. */
function withTokens(count: number, seat = 0, base = fixtureOf(4)): { fixture: Fixture; tokens: ObjectId[] } {
  const like = must(base.view.objects.find((object) => object.id === creaturesOf(base, seat)[0]))
  const from = Math.max(FIRST, ...base.view.objects.map((object) => object.id)) + 1
  const tokens = Array.from({ length: count }, (_, index) => from + index)
  const made = tokens.map((id) => {
    const { attachments: _attachments, counters: _counters, ...plain } = like
    return { ...plain, id, name: 'Goblin', kind: 'Token' as const, power: 1, toughness: 1 }
  })
  const { view } = base
  const battlefield = { ...view.battlefield, cards: [...(view.battlefield.cards ?? []), ...tokens] }
  return { fixture: { ...base, view: { ...view, battlefield, objects: [...view.objects, ...made] } }, tokens }
}

/** How many of `tokens` a sent attack has at each player. */
const sharesOf = (sent: unknown, tokens: readonly ObjectId[]): number[] => {
  const pairs = (sent as { DeclareAttackers: [ObjectId, { Player: number }][] }).DeclareAttackers
  return [1, 2, 3].map(
    (seat) => pairs.filter(([id, target]) => tokens.includes(id) && target.Player === seat).length,
  )
}

function attack(count: number, most?: number) {
  const { fixture, tokens } = withTokens(count)
  const table = renderCombat(
    {
      DeclareAttackers: {
        attackers: tokens.map((object) => ({ object, defenders: DEFENDERS })),
        ...(most === undefined ? {} : { most }),
      },
    },
    { fixture, options: { stacks: true } },
  )
  const sizes = (): number[] =>
    tokens.flatMap((id) => {
      const pile = table.container.querySelector(`button[data-object-id="${id}"]`)
      return pile === null ? [] : [Number(pile.getAttribute('data-stack') ?? 1)]
    })
  const sent = async (): Promise<number[]> => {
    expect(table.answer).not.toHaveBeenCalled()
    await table.user.click(table.button('Confirm attack'))
    return sharesOf(must(table.answer.mock.calls[0])[0], tokens)
  }
  return { ...table, tokens, first: must(tokens[0]), sizes, sent }
}

describe('an attack with a pile', () => {
  it.each([2, 5, 15])('sends all %i with one press and calls them back with another', async (count) => {
    const { user, card, first, sizes, marks, sent } = attack(count)
    expect(sizes()).toEqual([count])
    await user.click(card(first))
    expect(sizes()).toEqual([count])
    expect(marks().get(first)).toBe('selected')
    await user.click(card(first))
    expect(marks().get(first)).toBe('legal')
    await user.click(card(first))
    expect(await sent()).toEqual([count, 0, 0])
  })

  it.each<[number, number[]]>([
    [3, [1, 1, 1]],
    [14, [5, 5, 4]],
    [15, [5, 5, 5]],
  ])('splits %i evenly', async (count, shares) => {
    const { user, card, first, button, sizes, sent } = attack(count)
    await user.click(card(first))
    await user.click(button(`Split the ${count} evenly between the players`))
    expect(sizes()).toEqual(shares)
    expect(await sent()).toEqual(shares)
  })

  it('counts one more and one less at the player aimed at', async () => {
    const { user, card, first, button, sent } = attack(15)
    await user.click(card(first))
    await user.click(button('Split the 15 evenly between the players'))
    await user.click(button('One Goblin more at Bo'))
    expect(await sent()).toEqual([6, 5, 4])
  })

  it('leaves at home what the count takes out, and calls back one part of a split alone', async () => {
    const { user, card, first, tokens, button, sizes, sent } = attack(6)
    await user.click(card(first))
    await user.click(button('One Goblin less at Bo'))
    expect(sizes()).toEqual([5, 1])
    await user.click(button('Split the 6 evenly between the players'))
    await user.click(card(must(tokens[2])))
    expect(await sent()).toEqual([2, 0, 2])
  })

  it('takes no more of a pile than a rule lets attack', async () => {
    const { user, card, first, button, sent } = attack(6, 4)
    await user.click(card(first))
    expect(button('One Goblin more at Bo')).toBeDisabled()
    expect(await sent()).toEqual([4, 0, 0])
  })

  it('takes the keyboard as it takes a press', async () => {
    const { user, card, first, sent } = attack(4)
    card(first).focus()
    await user.keyboard(' ')
    expect(await sent()).toEqual([4, 0, 0])
  })
})

describe('a block against a pile', () => {
  it.each([2, 5, 15])('takes one of %i attackers at a time and says what is unblocked', async (count) => {
    const { fixture: table, tokens: attackers } = withTokens(count, 1)
    const { fixture, tokens: blockers } = withTokens(3, 0, table)
    const attacking: Fixture = {
      ...fixture,
      view: {
        ...fixture.view,
        combat: {
          ...fixture.view.combat,
          attackers_declared: true,
          attackers: attackers.map((object) => ({
            object,
            target: { Player: 0 },
            blocked: false,
            blockers: [],
          })),
        },
      },
    }
    const { user, card, text, button, answer, container } = renderCombat(
      { DeclareBlockers: { blockers: blockers.map((object) => ({ object, can_block: attackers })) } },
      { fixture: attacking, options: { stacks: true } },
    )
    const drawn = (ids: readonly ObjectId[]) =>
      ids.filter((id) => container.querySelector(`button[data-object-id="${id}"]`) !== null).length
    expect([drawn(attackers), drawn(blockers)]).toEqual([1, 1])
    await user.click(card(must(blockers[0])))
    await user.click(card(must(attackers[0])))
    expect([drawn(attackers), drawn(blockers)]).toEqual([2, 2])
    const left = count - 1
    expect(text()).toContain(`Not blocked yet: Goblin${left > 1 ? ` ×${left}` : ''}.`)
    await user.click(button(/^Confirm/))
    expect(answer.mock.calls).toEqual([[{ DeclareBlockers: [[blockers[0], attackers[0]]] }]])
  })
})
