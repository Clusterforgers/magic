/** Goal: questions that say the same of several kinds of target are one sentence, and any other keep their own words; the clause a quote marks is that of the first kind still open; a card that can pay a cost and be its target pays with the first press, and a second press takes it back. */
import { describe, expect, it } from 'vitest'
import type { Target } from '@/protocol/generated'
import { oneSentence, paidTargets, partsClause, pressedTarget } from './targetParts'
import type { Chosen, TargetPart } from './targetParts'

describe('the sentence of several kinds', () => {
  it.each([
    [
      ['Destroy target artifact.', 'Destroy target creature.', 'Destroy target land.'],
      'Destroy target artifact, creature and land.',
    ],
    [
      ['Destroy target nonblack creature.', 'Destroy target land.'],
      'Destroy target nonblack creature and target land.',
    ],
    [['Destroy target artifact.', 'Exile target creature.'], null],
    [['Destroy target artifact.', 'Destroy up to two target lands.'], null],
    [['Destroy target artifact. Draw a card.', 'Destroy target land.'], null],
    [['Destroy target artifact.'], null],
  ])('%j', (said, whole) => {
    expect(oneSentence(said)).toBe(whole)
  })
})

describe('the clause still asked', () => {
  const aim = { Player: 1 } as const
  const part = (max: number, clause?: [number, number]): TargetPart => ({
    options: { source: 1, spec: 0, min: 1, max, legal: [aim], can_cancel: true } as never,
    apart: [],
    clause,
  })
  const parts = [part(1, [0, 10]), part(2, [11, 20]), part(1)]
  it.each([
    ['nothing chosen', [[], [], []], [0, 10]],
    ['the first kind full', [[aim], [], []], [11, 20]],
    ['the second chosen before the first', [[], [aim, aim], []], [0, 10]],
    ['a kind with room for one more', [[aim], [aim], []], [11, 20]],
    ['a kind the card has no words for', [[aim], [aim, aim], []], null],
    ['every kind full', [[aim], [aim, aim], [aim]], null],
  ] as const)('%s', (_, chosen, clause) => {
    expect(partsClause(parts, chosen)).toEqual(clause)
  })
})

describe('a card that can pay and be the target', () => {
  const object = (id: number): Target => ({ Object: { id, counter: 0 } })
  const part = (ids: number[], pays = false): TargetPart => ({
    options: { source: 1, spec: 0, legal: ids.map(object), min: 1, max: 1, can_cancel: true, paid: [5, 6] },
    apart: [],
    ...(pays ? { pays } : {}),
  })
  const press = (parts: TargetPart[], ids: number[]) =>
    ids.reduce<Chosen>((chosen, id) => pressedTarget(parts, chosen, object(id)), [[], []])
  const chose = (chosen: Chosen) =>
    chosen.map((own) => own.map((one) => ('Object' in one ? one.Object.id : -1)))

  it.each([
    ['one pays, a foe is hit', [5, 6, 9], [5, 9], [[5], [9]], []],
    ['the foe first', [5, 6, 9], [9, 5], [[5], [9]], []],
    ['one pays, the other own is hit', [5, 6, 9], [5, 6], [[5], [6]], []],
    ['the one that pays is taken back', [5, 6, 9], [5, 5], [[], []], []],
    ['only cards that could pay can be hit', [5, 6], [5, 5], [[5], [5]], [5]],
  ])('%s', (_, legal, presses, want, lost) => {
    const parts = [part([5, 6], true), part(legal)]
    const chosen = press(parts, presses)
    expect(chose(chosen)).toEqual(want)
    expect(paidTargets(parts, chosen)).toEqual(lost.map(object))
  })
})
