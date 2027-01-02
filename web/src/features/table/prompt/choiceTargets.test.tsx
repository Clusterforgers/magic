/** Goal: a mode, a way to cast and an optional cost that lead to a target are asked with their targets: every target of every choice is marked, one that a single mode or way takes answers both at once, one that several take is held until the choice is pressed and closes the choices that do not take it, a press never pays or declines a cost, a choice pressed first answers alone, and a question without such targets marks nothing. */
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Answer, ChoiceTargets, DecisionKind, ObjectId, Target } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'
import { answerOfChoice, answerOfTarget, choicesFor, targetsOfChoices } from './choiceTargets'

const fixture = fixtureOf(2)
const source = must(creaturesOf(fixture, 0)[0])
const [foeA, foeB] = creaturesOf(fixture, 1) as [ObjectId, ObjectId]
const object = (id: ObjectId): Target => ({ Object: { id, counter: 0 } })
const FOE: Target = { Player: 1 }

const mode = (index: number): Answer => ({ ChooseMode: { Modes: [index] } })
const way = (index: number): Answer => ({ ChooseOption: index })
const costs = (...indices: number[]): Answer => ({ ChooseCosts: { Costs: indices } })
const leads = (choice: Answer, ...legal: Target[]): ChoiceTargets => ({
  choice,
  options: { source, spec: 0, legal, min: 1, max: 1, can_cancel: true },
})
const both = (choice: Answer, target: Target): Answer => ({
  AsOne: [choice, { ChooseTargets: { Targets: [target] } }],
})

const MODES: DecisionKind = {
  ChooseMode: {
    source,
    modes: [
      { index: 0, label: 'Destroy it' },
      { index: 1, label: 'Burn it' },
      { index: 2, label: 'Draw two cards' },
    ],
    min: 1,
    max: 1,
    repeat: false,
    can_cancel: true,
  },
}
const WAYS: DecisionKind = {
  ChooseOption: { source, options: [{ Label: 'Bounce one' }, { Label: 'Bounce all' }], can_cancel: true },
}
const KICKER: DecisionKind = {
  ChooseCosts: { source, optional: [{ index: 0, label: 'Kicker {4}' }], can_cancel: true },
}

function mount(kind: DecisionKind, choices: ChoiceTargets[]) {
  const asking = choices.length === 0 ? {} : { as_one: { times: 1, then: { Choices: choices } } }
  const table = renderDecision(kind, { asking })
  return { ...table, sent: () => table.answer.mock.calls.map(([answer]) => answer) }
}

describe('pure', () => {
  const choices = [leads(mode(0), object(foeA), object(foeB)), leads(mode(1), object(foeB), FOE)]
  it.each([
    ['one choice takes it', object(foeA), false, both(mode(0), object(foeA)), 1],
    ['another takes a player', FOE, false, both(mode(1), FOE), 1],
    ['two take it', object(foeB), false, undefined, 2],
    ['none takes it', object(source), false, undefined, 0],
    ['a cost is never answered by a target', object(foeA), true, undefined, 1],
  ])('%s', (_words, target, asks, answer, takers) => {
    expect(answerOfTarget(choices, target, { asks })).toEqual(answer)
    expect(choicesFor(choices, target)).toHaveLength(takers)
  })
  it('names every target once, and joins only what belongs together', () => {
    expect(targetsOfChoices(choices)).toEqual([object(foeA), object(foeB), FOE])
    expect(answerOfChoice(choices, mode(1), object(foeB))).toEqual(both(mode(1), object(foeB)))
    for (const [choice, held] of [
      [mode(1), object(foeA)],
      [mode(2), object(foeB)],
      [mode(0), null],
    ] as const)
      expect(answerOfChoice(choices, choice, held)).toBe(choice)
  })
})

describe('a mode with its target', () => {
  const choices = [leads(mode(0), object(foeA), object(foeB)), leads(mode(1), object(foeB), FOE)]

  it('is answered by a press on what it alone takes', async () => {
    const { user, card, marks, text, sent } = mount(MODES, choices)
    expect([...marks()].filter(([, mark]) => mark === 'legal').map(([id]) => id)).toEqual([foeA, foeB])
    expect(text()).toContain('Or press its target.')
    await user.click(card(foeA))
    expect(sent()).toEqual([both(mode(0), object(foeA))])
  })

  it('is asked for once its target is held, and only those that take it can be pressed', async () => {
    const { user, card, button, text, sent } = mount(MODES, choices)
    await user.click(card(foeB))
    expect(sent()).toEqual([])
    expect(text()).toContain('Target: ')
    expect(button('Draw two cards')).toHaveAttribute('aria-disabled', 'true')
    await user.click(button('Burn it'))
    expect(sent()).toEqual([both(mode(1), object(foeB))])
  })

  it('lets go of the target at a second press, and a mode pressed first answers alone', async () => {
    const { user, card, button, sent } = mount(MODES, choices)
    await user.click(card(foeB))
    await user.click(card(foeB))
    await user.click(button('Draw two cards'))
    expect(sent()).toEqual([mode(2)])
  })
})

describe('the window of the choices on a phone', () => {
  const PHONE = { viewport: { width: 390, height: 844 } }
  it.each([
    ['leaves the table open to the press on a target', [leads(mode(0), object(foeA))], true],
    ['covers it where only the choices answer', [], false],
  ])('%s', (_words, choices, through) => {
    const asking = choices.length === 0 ? {} : { as_one: { times: 1, then: { Choices: choices } } }
    renderDecision(MODES, { asking, options: PHONE })
    const window = document.querySelector('[data-slot="decision-window"]')
    expect(window).not.toBeNull()
    expect(window?.hasAttribute('data-through')).toBe(through)
  })
})

describe('the other choices', () => {
  it('a way to cast takes the target it alone has', async () => {
    const { user, card, sent } = mount(WAYS, [leads(way(0), object(foeA))])
    await user.click(card(foeA))
    expect(sent()).toEqual([both(way(0), object(foeA))])
  })

  it.each([
    ['without', 0, costs()],
    ['with', 1, costs(0)],
  ])('a kicker is asked for after its target: %s', async (_words, place, choice) => {
    const { user, card, container, sent } = mount(KICKER, [
      leads(costs(), object(foeA)),
      leads(costs(0), object(foeA)),
    ])
    await user.click(card(foeA))
    expect(sent()).toEqual([])
    const lines = container.querySelectorAll<HTMLElement>('[data-slot="cost-list"] button')
    await user.click(must(lines[place]))
    expect(sent()).toEqual([both(choice, object(foeA))])
  })

  it.each([
    ['modes', MODES],
    ['ways', WAYS],
    ['costs', KICKER],
  ])('%s without targets mark nothing and say nothing of them', (_words, kind) => {
    const { marks, text } = mount(kind, [])
    expect(marks().size).toBe(0)
    expect(text()).not.toContain('target')
    expect(screen.queryByText(/Or press/)).toBeNull()
  })
})
