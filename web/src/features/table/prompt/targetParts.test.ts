/** Goal: questions that say the same of several kinds of target are one sentence, and any other keep their own words. */
import { describe, expect, it } from 'vitest'
import { oneSentence } from './targetParts'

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
