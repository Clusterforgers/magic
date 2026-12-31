// Goal: a card is closed exactly while no kind is left for it beside the cards chosen, a chosen card moving to another of its kinds to make room.
import { describe, expect, it } from 'vitest'
import { standTogether, withoutKind } from './cardKinds'

const ARTIFACT = 1
const CREATURE = 2
const LAND = 4

describe('cards that stand for a kind each', () => {
  it.each([
    ['none', [], true],
    ['one of each', [ARTIFACT, CREATURE, LAND], true],
    ['two of a kind', [LAND, LAND], false],
    ['an artifact creature makes room', [ARTIFACT | CREATURE, ARTIFACT], true],
    ['three for two kinds', [ARTIFACT | CREATURE, ARTIFACT, CREATURE], false],
  ])('%s', (_, kinds, expected) => {
    expect(standTogether(kinds)).toBe(expected)
  })

  it.each([
    ['nothing chosen', [], []],
    ['a land chosen closes the other land', [14], [15]],
    ['an artifact creature closes nothing', [11], []],
    ['both of them close the rest of their kinds', [11, 12], [13]],
  ])('%s', (_, chosen, closed) => {
    const from = [11, 12, 13, 14, 15]
    const kinds = [ARTIFACT | CREATURE, CREATURE, CREATURE, LAND, LAND]
    expect([...withoutKind(from, kinds, chosen)]).toEqual(closed)
    expect([...withoutKind(from, undefined, chosen)]).toEqual([])
  })
})
