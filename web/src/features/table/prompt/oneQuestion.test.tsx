/** Goal: what belongs together is one question in the prompts: targets take their shares with the press, wear them on the table and are sent with them in one answer; several mana are answered with one press for one colour or as a mix; the same question about each of several cards is one prompt that sends an answer for each and never more yeses than can be paid for; and equal cards stand once with their count, are taken one by one and put back one by one. */
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ObjectId, Target, TargetOptions } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'

const fixture = fixtureOf(2)
const source = must(creaturesOf(fixture, 0)[0])
const [foeA, foeB] = creaturesOf(fixture, 1) as [ObjectId, ObjectId]
const object = (id: ObjectId): Target => ({ Object: { id, counter: 0 } })
const FOE: Target = { Player: 1 }

describe('targets with their shares', () => {
  function mount(given: Partial<TargetOptions> = {}) {
    const legal = [object(foeA), object(foeB), FOE]
    const divide = { total: 3, text: 'Divide 3 damage among the targets.', lethal: [2, null, null] }
    const table = renderDecision({
      ChooseTargets: { source, spec: 0, legal, min: 1, max: 3, can_cancel: true, divide, ...given },
    })
    return { ...table, confirm: () => table.button('Confirm targets') }
  }

  it('are given by pressing the target again and sent in one answer', async () => {
    const { user, card, confirm, notes, answer } = mount()
    await user.click(card(foeA))
    expect(notes().get(foeA)).toBe('1')
    expect(confirm()).toBeDisabled()
    await user.click(card(foeA))
    expect(notes().get(foeA)).toBe('2 · dies')
    await user.click(card(foeB))
    await user.click(confirm())
    expect(answer.mock.calls).toEqual([
      [
        {
          ChooseTargets: {
            Shares: [
              [object(foeA), 2],
              [object(foeB), 1],
            ],
          },
        },
      ],
    ])
  })

  it('give what is left with one button, and Undo takes back one press', async () => {
    const { user, card, button, confirm, notes, answer } = mount()
    await user.click(card(foeA))
    await user.click(button('Give all 3'))
    expect(notes().get(foeA)).toBe('3 · dies')
    await user.click(button('Undo'))
    expect(notes().get(foeA)).toBe('1')
    await user.click(
      button(
        'More for ' +
          must(
            within(screen.getByRole('list', { name: 'Your targets and their shares' }))
              .getByRole('spinbutton')
              .getAttribute('aria-label'),
          ).replace('Amount for ', ''),
      ),
    )
    await user.click(within(screen.getByRole('group', { name: 'Players' })).getByRole('button'))
    await user.click(confirm())
    expect(answer.mock.calls[0]?.[0]).toEqual({
      ChooseTargets: {
        Shares: [
          [object(foeA), 2],
          [FOE, 1],
        ],
      },
    })
  })

  it('are not asked for where none is chosen, nor where one target takes it all', async () => {
    const none = mount({ min: 0 })
    await none.user.click(none.confirm())
    expect(none.answer.mock.calls[0]?.[0]).toEqual({ ChooseTargets: { Targets: [] } })
    none.unmount()
    const one = mount({ max: 1 })
    await one.user.click(one.card(foeA))
    expect(one.answer.mock.calls[0]?.[0]).toEqual({ ChooseTargets: { Targets: [object(foeA)] } })
  })
})

describe('several mana', () => {
  const mount = () =>
    renderDecision(
      {
        ChooseOption: {
          source,
          options: [{ Color: 'Black' }, { Color: 'Green' }],
          text: 'Choose a type of mana.',
        },
      },
      { asking: { as_one: { times: 4 } } },
    )
  const one = (index: number) => ({ ChooseOption: index })

  it('are all one colour with one press or one key', async () => {
    const { user, button, answer } = mount()
    await user.click(button('All 4 green'))
    expect(answer.mock.calls[0]?.[0]).toEqual({ AsOne: [one(1), one(1), one(1), one(1)] })
  })

  it('are mixed, and Confirm waits for all of them', async () => {
    const { user, button, answer } = mount()
    await user.click(button('More black'))
    expect(button('Confirm mix')).toBeDisabled()
    for (let at = 0; at < 5; at += 1) await user.click(button('More green'))
    expect(screen.getByRole('status', { name: '3 green' })).toBeVisible()
    await user.click(button('Confirm mix'))
    expect(answer.mock.calls[0]?.[0]).toEqual({ AsOne: [one(0), one(1), one(1), one(1)] })
  })
})

describe('the same question about each of several cards', () => {
  const cards = creaturesOf(fixture, 0).slice(0, 3)
  const mount = (most_yes?: number) =>
    renderDecision(
      { YesNo: { source, text: 'Pay 4 life?' } },
      { asking: { as_one: { times: 3, cards, ...(most_yes === undefined ? {} : { most_yes }) } } },
    )

  it('is answered on the cards and sent once', async () => {
    const { user, card, button, answer, marks } = mount()
    await user.click(card(must(cards[1])))
    expect(marks().get(must(cards[1]))).toBe('selected')
    await user.click(button('No for 2, Yes for 1'))
    expect(answer.mock.calls).toEqual([[{ AsOne: [{ YesNo: false }, { YesNo: true }, { YesNo: false }] }]])
  })

  it('gives every card one answer, where that can be paid for', async () => {
    const free = mount()
    await free.user.click(free.button('Yes for all'))
    expect(free.button('Yes for all 3')).toBeEnabled()
    expect(screen.queryByRole('button', { name: 'Yes for all' })).toBeNull()
    free.unmount()
    const { user, card, button } = mount(1)
    expect(screen.queryByRole('button', { name: 'Yes for all' })).toBeNull()
    await user.click(card(must(cards[0])))
    await user.click(card(must(cards[1])))
    expect(button('No for 2, Yes for 1')).toBeEnabled()
  })

  it('has the answers of a small choice on each card', async () => {
    const { user, answer, button } = renderDecision(
      { ChooseOption: { source, options: [{ Label: 'Top' }, { Label: 'Bottom' }], text: 'Choose one.' } },
      { asking: { as_one: { times: 3, cards } } },
    )
    await user.click(must(screen.getAllByRole('button', { name: 'Bottom' })[2]))
    await user.click(button('Top for 2, Bottom for 1'))
    expect(answer.mock.calls[0]?.[0]).toEqual({
      AsOne: [{ ChooseOption: 0 }, { ChooseOption: 0 }, { ChooseOption: 1 }],
    })
  })
})

describe('equal cards', () => {
  /** The table with four more cards equal to one of the viewer's creatures, the last of them tapped. */
  function mount(min: number, max: number) {
    const table = structuredClone(fixture)
    const model = must(table.view.objects.find((one) => one.id === source))
    const state = { ...must(model.permanent), tapped: false, damage: 0, summoning_sick: false }
    const ids = [9001, 9002, 9003, 9004]
    for (const id of ids)
      table.view.objects.push({
        ...model,
        id,
        attachments: [],
        counters: [],
        permanent: { ...state, tapped: id === 9004 },
      })
    const rendered = renderDecision({ ChooseCards: { source, from: ids, min, max } }, { fixture: table })
    const tiles = () => [...rendered.container.querySelectorAll<HTMLElement>('button[data-candidate]')]
    return { ...rendered, tiles, name: model.name }
  }

  it('stand once with their count, and one that differs apart with the reason', () => {
    const { tiles, name } = mount(2, 2)
    expect(tiles().map((tile) => tile.getAttribute('aria-label'))).toEqual([
      `${name} 1, 3 of them`,
      `${name} 2, tapped`,
    ])
    expect(tiles().map((tile) => tile.querySelector('[data-slot="card-count"]')?.textContent)).toEqual([
      '×3',
      undefined,
    ])
  })

  it('are taken one by one and put back one by one', async () => {
    const { user, tiles, answer, button, name } = mount(0, 3)
    await user.click(must(tiles()[0]))
    await user.click(must(tiles()[0]))
    expect(tiles()[0]).toHaveAttribute('aria-label', `${name} 1, 2 of 3 chosen`)
    await user.click(button(/^Put back one/))
    expect(tiles()[0]).toHaveAttribute('aria-label', `${name} 1, 1 of 3 chosen`)
    await user.click(must(tiles()[1]))
    await user.click(button('Confirm'))
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseCards: [9001, 9004] })
  })

  it('a choice of one takes one of them and gives it back on the next press', async () => {
    const { user, tiles, button } = mount(1, 1)
    await user.click(must(tiles()[0]))
    expect(button('Confirm')).toBeEnabled()
    await user.click(must(tiles()[0]))
    expect(button('Confirm')).toBeDisabled()
  })
})
