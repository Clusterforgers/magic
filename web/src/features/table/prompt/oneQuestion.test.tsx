/** Goal: what belongs together is one question in the prompts: targets take their shares with the press, wear them on the table and are sent with them in one answer; several mana are answered with one press for one colour or as a mix; the same question about each of several cards is one prompt that sends an answer for each and never more yeses than can be paid for; a yes that leads to a number is asked with it, targets that X counts say the X, a search with two places says where each card goes, cards a yes leads to are chosen beside its No, targets of several kinds are chosen in any order and sent in the order they are announced, a card that two kinds may take is lit for both, the card that pays and the target after it too; and equal cards stand once with their count, are taken one by one and put back one by one. */
import { renderHook, screen, within } from '@testing-library/react'
import { useBoardBadges } from './detail/boardBadges'
import { useMarkedClauses } from './detail/openClauses'
import { describe, expect, it } from 'vitest'
import type { LaterView, ObjectId, Target, TargetOptions, Then } from '@/protocol/generated'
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
    return { ...table, confirm: () => table.button(/^(Confirm targets|Choose none)$/) }
  }

  it.each([
    ['the last press of a cast', true],
    ['Confirm for a trigger', false],
  ])('are given by pressing the target again and sent in one answer by %s', async (_words, can_cancel) => {
    const { user, card, confirm, notes, answer } = mount({ can_cancel })
    await user.click(card(foeA))
    expect(notes().get(foeA)).toBe('1')
    // Where the last press answers there is no Confirm that could not be pressed.
    if (can_cancel) expect(screen.queryByRole('button', { name: /^Confirm targets/ })).toBeNull()
    else expect(confirm()).toBeDisabled()
    await user.click(card(foeA))
    expect(notes().get(foeA)).toBe('2 · dies')
    await user.click(card(foeB))
    expect(answer).toHaveBeenCalledTimes(can_cancel ? 1 : 0)
    if (!can_cancel) await user.click(confirm())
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
    const { user, card, button, notes, answer } = mount()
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
    expect(answer).toHaveBeenCalledTimes(1)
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

describe('a may that leads to cards', () => {
  const mine = creaturesOf(fixture, 0).slice(0, 3)
  const mount = (given: { min?: number; max?: number } = {}) =>
    renderDecision(
      { YesNo: { source, text: 'Sacrifice a creature?' } },
      {
        asking: {
          question: 'Sacrifice a creature?',
          yes: 'Sacrifice a creature',
          as_one: {
            times: 1,
            then: { Cards: { source, from: mine, min: 1, max: 1, text: 'Sacrifice a creature.', ...given } },
          },
        },
      },
    )

  it('is answered by the press on the card, or by No', async () => {
    const taken = mount()
    expect(taken.text()).toContain('Sacrifice a creature?')
    expect(mine.map((id) => taken.marks().get(id))).toEqual(['legal', 'legal', 'legal'])
    await taken.user.click(taken.card(must(mine[1])))
    expect(taken.answer.mock.calls).toEqual([[{ ChooseCards: [mine[1]] }]])
    taken.unmount()
    const left = mount()
    await left.user.click(left.button("Don't"))
    expect(left.answer.mock.calls).toEqual([[{ YesNo: false }]])
    left.unmount()
    const keyed = mount()
    await keyed.user.keyboard('n')
    expect(keyed.answer.mock.calls).toEqual([[{ YesNo: false }]])
  })

  it('of several waits for Confirm, which comes with the last card it needs', async () => {
    const { user, card, button, answer } = mount({ min: 2, max: 2 })
    await user.click(card(must(mine[0])))
    expect(screen.queryByRole('button', { name: /^Confirm(?=:|$)/ })).toBeNull()
    expect(button("Don't")).toBeEnabled()
    await user.click(card(must(mine[2])))
    await user.click(button(/^Confirm(?=:|$)/))
    expect(answer.mock.calls).toEqual([[{ ChooseCards: [mine[0], mine[2]] }]])
  })
})

describe('targets of several kinds', () => {
  const mine = creaturesOf(fixture, 0)
  const own = must(mine[1])
  const base = { source, spec: 0, min: 1, max: 1, can_cancel: true }
  const of = (...legal: Target[]): TargetOptions => ({ ...base, legal }) as TargetOptions
  const targets = (...Targets: Target[]) => ({ ChooseTargets: { Targets } })
  const mount = (first: Partial<TargetOptions>, later: LaterView[]) =>
    renderDecision(
      { ChooseTargets: { ...of(object(foeA), object(foeB)), ...first } },
      { asking: { question: 'Destroy target creature.', later } },
    )
  const sentence = (): string => document.querySelector('[data-slot="prompt-text"]')?.textContent ?? ''
  const steps = (): string[] =>
    [...document.querySelectorAll('[data-slot="prompt-step"]')].map((one) => one.textContent ?? '')

  it('are all asked for at once, filled in any order and sent in the order announced', async () => {
    const { user, card, marks, answer } = mount({}, [
      { options: of(object(own)), question: 'Put a +1/+1 counter on target creature you control.' },
    ])
    expect(sentence()).toMatch(/Destroy target creature\. Put a \+1\/\+1 counter/u)
    expect([foeA, foeB, own].map((id) => marks().get(id))).toEqual(['legal', 'legal', 'legal'])
    await user.click(card(own))
    expect(answer).not.toHaveBeenCalled()
    expect(sentence()).toMatch(/Destroy target creature\.$/u)
    expect(steps()).toHaveLength(1)
    await user.click(card(foeB))
    expect(answer.mock.calls).toEqual([[{ AsOne: [targets(object(foeB)), targets(object(own))] }]])
  })

  it('give each press to the first kind that is open to it, and a chip takes its target back', async () => {
    const both = of(object(foeA), object(foeB))
    const { user, card, answer } = mount({}, [{ options: both, apart: [0], question: 'Tap another.' }])
    // One target fits both, so the sentence says which question the press answers.
    expect(sentence()).toMatch(/First: destroy target creature\. Then: tap another\.$/u)
    await user.click(card(foeA))
    // The same one again is no other target: the press takes it back.
    await user.click(card(foeA))
    expect(steps()).toHaveLength(0)
    await user.click(card(foeA))
    await user.click(must(document.querySelector('[data-slot="prompt-step"]')))
    expect(steps()).toHaveLength(0)
    expect(answer).not.toHaveBeenCalled()
    await user.click(card(foeB))
    await user.click(card(foeA))
    expect(answer.mock.calls).toEqual([[{ AsOne: [targets(object(foeB)), targets(object(foeA))] }]])
  })

  it('light a card again that another kind may take as well, and say that it is chosen once', async () => {
    const only = { legal: [object(foeA)] }
    const { user, card, marks, notes, answer } = mount(only, [
      { options: of(object(foeA)), question: 'Put two +1/+1 counters on target creature.' },
    ])
    await user.click(card(foeA))
    expect(steps()).toHaveLength(1)
    expect(marks().get(foeA)).toBe('legal')
    expect(notes().get(foeA)).toBe('Chosen once')
    expect(sentence()).toMatch(/Put two \+1\/\+1 counters on target creature\.$/u)
    await user.click(card(foeA))
    expect(answer.mock.calls).toEqual([[{ AsOne: [targets(object(foeA)), targets(object(foeA))] }]])
  })

  it('may be fewer where the card allows it, with Confirm once every kind has enough', async () => {
    const few = { ...of(object(own)), min: 0 }
    const { user, card, button, answer } = mount({ min: 0 }, [{ options: few }])
    expect(button('Choose none')).toBeEnabled()
    await user.click(card(foeA))
    await user.click(button(/^Confirm targets/))
    expect(answer.mock.calls).toEqual([[{ AsOne: [targets(object(foeA)), targets()] }]])
  })
})

/** What the card's words mark now, for a card that asks about `clause` and the `also` beside it. */
const marked = (clause: [number, number], also: [number, number][] = []) =>
  renderHook(() => useMarkedClauses(clause, also)).result.current

describe('the marks in the words of the card that asks', () => {
  const mine = creaturesOf(fixture, 0)
  const own = must(mine[1])
  const KILL: [number, number] = [0, 24]
  const GROW: [number, number] = [25, 80]
  const chips = (): string[] =>
    [...document.querySelectorAll('[data-slot="prompt-step"]')].map((one) => one.textContent ?? '')

  it.each([
    ['the first kind', () => foeA, [GROW]],
    ['the later kind', () => own, [KILL]],
  ])('leave the clause of %s once it is chosen and come back with it', async (_kind, pressed, left) => {
    const of = (id: ObjectId): TargetOptions =>
      ({ source, spec: 0, min: 1, max: 1, can_cancel: true, legal: [object(id)] }) as TargetOptions
    const { user, card, unmount } = renderDecision(
      { ChooseTargets: of(foeA) },
      { asking: { clause: KILL, later: [{ options: of(own), clause: GROW }] } },
    )
    expect(marked(KILL, [GROW])).toEqual([KILL, GROW])
    await user.click(card(pressed()))
    expect(marked(KILL, [GROW])).toEqual(left)
    expect(chips()).toEqual([expect.stringMatching(/^→ /u)])
    await user.click(must(document.querySelector('[data-slot="prompt-step"]')))
    expect(marked(KILL, [GROW])).toEqual([KILL, GROW])
    // The next question marks its own.
    unmount()
    expect(marked(GROW)).toEqual([GROW])
  })

  it.each([
    ['pays', () => own, 'target creature', /^Pays: /u],
    ['is aimed at', () => foeA, 'Sacrifice a creature', /^→ /u],
  ])('name what is open beside a card that %s, and its chip says so', async (_what, pressed, open, chip) => {
    const text = 'Sacrifice a creature: It deals 1 damage to target creature.'
    const cost: [number, number] = [0, 'Sacrifice a creature'.length]
    const then: Then = {
      Target: {
        source,
        spec: 0,
        min: 1,
        max: 1,
        can_cancel: true,
        wording: 'target creature',
        legal: [object(foeA)],
      },
    }
    const { user, card } = renderDecision(
      {
        ChooseCards: { source, from: [own], min: 1, max: 1, text: 'Sacrifice a creature.', can_cancel: true },
      },
      { asking: { text, clause: cost, as_one: { times: 1, then } } },
    )
    await user.click(card(pressed()))
    expect(marked(cost).map(([from, to]) => text.slice(from, to))).toEqual([open])
    expect(chips()).toEqual([expect.stringMatching(chip)])
  })
})

/** The badges drawn on cards of the table now. */
const readBadges = () => renderHook(useBoardBadges).result.current.badges

describe('a card that pays and the target after it', () => {
  const mine = creaturesOf(fixture, 0)
  const own = must(mine[1])
  const other = must(mine[2])
  const target: TargetOptions = {
    source,
    spec: 0,
    min: 1,
    max: 1,
    can_cancel: true,
    wording: 'target creature',
    legal: [object(foeA), object(foeB), FOE],
  }
  const mount = (then: Then | undefined, question = 'Sacrifice a creature.') =>
    renderDecision(
      {
        ChooseCards: {
          source,
          from: [own, other],
          min: 1,
          max: 1,
          text: question,
          can_cancel: true,
        },
      },
      then === undefined ? {} : { asking: { as_one: { times: 1, then } } },
    )
  const whole = { AsOne: [{ ChooseCards: [own] }, { ChooseTargets: { Targets: [object(foeA)] } }] }

  it.each([
    ['the card first', [own, foeA]],
    ['the target first', [foeA, own]],
  ])('are one question, answered in the order of the rules: %s', async (_words, presses) => {
    const { user, card, marks, notes, text, answer } = mount({ Target: target })
    expect([own, other, foeA, foeB].map((id) => marks().get(id))).toEqual(Array(4).fill('legal'))
    expect(text()).toMatch(/Choose both, in either order: sacrifice a creature\. .*target creature/u)
    // What pays says so to a screen reader; a badge would lie over the name the choice goes by.
    for (const id of [own, other]) expect(card(id)).toHaveAccessibleName(/Pays the cost/u)
    expect(card(foeA)).not.toHaveAccessibleName(/Pays the cost/u)
    expect([own, other].map((id) => notes().get(id))).toEqual([undefined, undefined])
    await user.click(card(must(presses[0])))
    expect(answer).not.toHaveBeenCalled()
    await user.click(card(must(presses[1])))
    expect(answer.mock.calls).toEqual([[whole]])
  })

  it('say which comes first where a card can be either: it pays, and the next press aims', async () => {
    const either = { ...target, legal: [object(own), object(other), object(foeA)], paid: [own, other] }
    const { user, card, text, answer } = mount({ Target: either })
    expect(text()).toMatch(/Press the card that pays, then the target: sacrifice a creature/u)
    expect(screen.getByText(/^Your decision:/u)).toHaveTextContent('Choose a card and a target')
    // Every card stands on the table: no empty group is read out.
    expect(screen.queryByRole('group', { name: 'Legal targets' })).toBeNull()
    for (const id of [own, other]) expect(card(id)).toHaveAccessibleName(/Pays the cost/u)
    expect(card(foeA)).toHaveAccessibleName(/, Target/u)
    const signs = () => readBadges().flatMap(({ id, label }) => (label === 'pays' ? [id] : []))
    expect(signs()).toEqual([own, other])
    await user.click(card(own))
    expect(signs()).toEqual([own])
    expect(card(own)).toHaveAccessibleName(/Pays the cost/u)
    expect(card(other)).toHaveAccessibleName(/, Target/u)
    // The other one is aimed at, not taken by the cost: nothing is lost and nothing warns.
    await user.click(card(other))
    expect(answer.mock.calls).toEqual([
      [{ AsOne: [{ ChooseCards: [own] }, { ChooseTargets: { Targets: [object(other)] } }] }],
    ])
  })

  it('take the target first too where only it can be the target', async () => {
    const either = { ...target, legal: [object(own), object(other), object(foeA)], paid: [own, other] }
    const { user, card, answer } = mount({ Target: either })
    await user.click(card(foeA))
    await user.click(card(own))
    expect(answer.mock.calls).toEqual([[whole]])
  })

  it('say the target once where the cost names it, and then what is still open', async () => {
    const said = 'Sacrifice a creature so that target creature cannot block.'
    const { user, card, text } = mount({ Target: target }, said)
    expect(text()).toMatch(/in either order: sacrifice a creature so that target creature cannot block\.$/u)
    await user.click(card(foeA))
    expect(text()).toContain(said)
    expect(text()).not.toContain('either order')
  })

  it('may be taken back one by one, and stay apart where the server asks so', async () => {
    const joint = mount({ Target: target })
    await joint.user.click(joint.card(other))
    await joint.user.click(joint.card(other))
    await joint.user.click(joint.card(own))
    await joint.user.click(joint.card(foeA))
    expect(joint.answer.mock.calls).toEqual([[whole]])
    joint.unmount()
    const apart = mount(undefined)
    expect(apart.marks().get(foeA)).not.toBe('legal')
    await apart.user.click(apart.card(own))
    expect(apart.answer.mock.calls).toEqual([[{ ChooseCards: [own] }]])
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

describe('a question asked with the one its answer leads to', () => {
  const pay = () =>
    renderDecision(
      { YesNo: { source, text: 'Pay {X}?' } },
      {
        asking: {
          name: 'Minds Aglow',
          question: 'Pay {X}?',
          yes: 'Pay {X}',
          as_one: { times: 1, then: { Number: { source, min: 0, max: 3, text: 'Choose a value for X.' } } },
        },
      },
    )

  it('takes how much to pay with one answer, or none', async () => {
    const { user, text, button, answer, unmount } = pay()
    expect(text()).toContain('How much mana do you pay?')
    await user.clear(screen.getByRole('spinbutton'))
    await user.type(screen.getByRole('spinbutton'), '4')
    expect(button('Choose')).toBeDisabled()
    await user.clear(screen.getByRole('spinbutton'))
    await user.type(screen.getByRole('spinbutton'), '2')
    await user.click(button('Pay 2'))
    expect(answer.mock.calls).toEqual([[{ AsOne: [{ YesNo: true }, { ChooseNumber: { Number: 2 } }] }]])
    unmount()
    const refused = pay()
    await refused.user.click(refused.button("Don't"))
    expect(refused.answer.mock.calls).toEqual([[{ YesNo: false }]])
  })

  it('makes X the number of the targets chosen, with the cost they come to', async () => {
    const legal = [object(foeA), object(foeB)]
    const { user, card, text, button, answer } = renderDecision(
      {
        ChooseNumber: {
          source,
          min: 0,
          max: 2,
          text: 'Choose a value for X.',
          cost: ['Blue', 'Blue'].map((color) => ({ Colored: color }) as never),
          per_x: 1,
          can_cancel: true,
        },
      },
      {
        asking: {
          as_one: {
            times: 1,
            then: {
              Targets: {
                source,
                spec: 0,
                legal,
                min: 0,
                max: 2,
                can_cancel: true,
                wording: 'X target creatures',
              },
            },
          },
        },
      },
    )
    expect(text()).toContain('choose X target creatures, up to 2.')
    await user.click(card(foeA))
    expect(text()).toContain('X is 1.')
    expect(screen.getByLabelText(/^Total cost/)).toBeVisible()
    await user.click(button('Confirm X = 1'))
    expect(answer.mock.calls).toEqual([[{ ChooseTargets: { Targets: [object(foeA)] } }]])
  })

  it('says where each card of a search goes, in the order they were chosen or swapped', async () => {
    const found = creaturesOf(fixture, 0).slice(0, 3)
    const { user, card, text, button, answer } = renderDecision(
      { ChooseCards: { source, from: found, min: 0, max: 2, text: 'Search your library.' } },
      {
        asking: {
          as_one: { times: 1, then: { Split: 1 } },
          places: ['onto the battlefield tapped', 'into your hand'],
        },
      },
    )
    const [one, two] = found as [ObjectId, ObjectId]
    expect(text()).toContain(
      'Find up to 2. The first goes onto the battlefield tapped, the other into your hand.',
    )
    await user.click(card(one))
    expect(text()).toContain('The next goes into your hand.')
    expect(button('Swap')).toBeDisabled()
    await user.click(card(two))
    await user.click(button('Swap'))
    await user.click(button(/^Confirm(?=:|$)/))
    expect(answer.mock.calls).toEqual([[{ AsOne: [{ ChooseCards: [two, one] }, { ChooseCards: [two] }] }]])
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
    await user.click(button(/^Confirm(?=:|$)/))
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseCards: [9001, 9004] })
  })

  it('a choice of one takes one of them with the press', async () => {
    const { user, tiles, answer } = mount(1, 1)
    await user.click(must(tiles()[1]))
    expect(answer.mock.calls[0]?.[0]).toEqual({ ChooseCards: [9004] })
  })
})
