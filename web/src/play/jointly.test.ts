/** Goal: an X whose targets count it is asked as its targets, a cost paid any number of times as its cards, and both are answered with the number first; a may as the cards its yes leads to, which are the yes; every other decision and answer passes as it is. */
import { describe, expect, it } from 'vitest'
import type { Answer, AskingView, CardsOptions, Decision, Target, TargetOptions } from '@/protocol/generated'
import { asAnswered, asShown } from './jointly'

const object = (id: number): Target => ({ Object: { id, counter: 0 } })
const Targets: TargetOptions = {
  source: 1,
  spec: 0,
  legal: [object(2), object(3)],
  min: 0,
  max: 2,
  can_cancel: true,
}
const number = { source: 1, min: 0, max: 2, text: 'Choose a value for X.', can_cancel: true }
const x: Decision = { player: 0, kind: { ChooseNumber: number } }
const targets = (...ids: number[]): Answer => ({ ChooseTargets: { Targets: ids.map(object) } })

describe('the targets X counts', () => {
  const asking: AskingView = { name: 'Curse of the Swine', as_one: { times: 1, then: { Targets } } }

  it('are asked in place of X', () => {
    expect(asShown(x, asking)).toEqual({
      decision: { player: 0, kind: { ChooseTargets: Targets } },
      counts: number,
    })
  })

  it.each([
    [targets(), { ChooseNumber: { Number: 0 } }],
    [targets(3), { AsOne: [{ ChooseNumber: { Number: 1 } }, targets(3)] }],
    [targets(2, 3), { AsOne: [{ ChooseNumber: { Number: 2 } }, targets(2, 3)] }],
    ['Undo' as const, 'Undo'],
  ])('%j is sent as %j', (given, sent) => {
    expect(asAnswered({ counts: number }, given)).toEqual(sent)
  })

  it.each<AskingView | undefined>([
    undefined,
    { name: 'Fireball' },
    { name: 'Minds Aglow', as_one: { times: 1, then: { Number: number } } },
    { name: 'Cultivate', as_one: { times: 1, then: { Split: 1 } } },
  ])('and nothing else is changed: %j', (other) => {
    expect(asShown(x, other)).toEqual({ decision: x })
    expect(asAnswered({}, targets(2))).toEqual(targets(2))
  })
})

describe('the cards of a cost paid any number of times', () => {
  const Cards: CardsOptions = {
    source: 1,
    from: [2, 3],
    min: 0,
    max: 2,
    text: 'Sacrifice any number of creatures.',
    can_cancel: true,
  }
  const times = { ...number, text: 'Choose how many times to pay Sacrifice a creature.' }

  it('are asked in place of the number', () => {
    const asked: Decision = { player: 0, kind: { ChooseNumber: times } }
    expect(asShown(asked, { name: 'Plumb the Forbidden', as_one: { times: 1, then: { Cards } } })).toEqual({
      decision: { player: 0, kind: { ChooseCards: Cards } },
      counts: times,
    })
  })

  it.each<[Answer, Answer]>([
    [{ ChooseCards: [] }, { ChooseNumber: { Number: 0 } }],
    [{ ChooseCards: [3] }, { AsOne: [{ ChooseNumber: { Number: 1 } }, { ChooseCards: [3] }] }],
    [{ ChooseCards: [3, 2] }, { AsOne: [{ ChooseNumber: { Number: 2 } }, { ChooseCards: [3, 2] }] }],
    ['Undo', 'Undo'],
  ])('%j is sent as %j', (given, sent) => {
    expect(asAnswered({ counts: times }, given)).toEqual(sent)
  })
})

describe('the cards a yes leads to', () => {
  const Cards: CardsOptions = { source: 1, from: [2, 3], min: 1, max: 1, text: 'Sacrifice a creature.' }
  const YesNo = { source: 1, text: 'Sacrifice a creature?' }
  const asked: Decision = { player: 0, kind: { YesNo } }
  const asking: AskingView = { name: 'Ogre', as_one: { times: 1, then: { Cards } } }

  it('are asked in place of the yes, but for triggers that share one answer', () => {
    expect(asShown(asked, asking)).toEqual({
      decision: { player: 0, kind: { ChooseCards: Cards } },
      may: YesNo,
    })
    expect(asShown(asked, { ...asking, same: 2 })).toEqual({ decision: asked })
  })

  it.each<[Answer, Answer]>([
    [{ ChooseCards: [3] }, { AsOne: [{ YesNo: true }, { ChooseCards: [3] }] }],
    [{ YesNo: false }, { YesNo: false }],
  ])('%j is sent as %j', (given, sent) => {
    expect(asAnswered({ may: YesNo }, given)).toEqual(sent)
  })
})
