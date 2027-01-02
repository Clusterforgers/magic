/** Goal: questions that say the same of several kinds of target are one sentence, and any other keep their own words; the clause a quote marks is that of the first kind still open. */
import { describe, expect, it } from 'vitest'
import { oneSentence, partsClause } from './targetParts'
import type { TargetPart } from './targetParts'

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
