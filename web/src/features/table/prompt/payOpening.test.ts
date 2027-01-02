/** Goal: a payment opens with the one the game proposes whatever its sources add: mana a trigger adds to a tap counts with the tap where it may be spent on this cost and never where it may not. */
import { describe, expect, it } from 'vitest'
import type { ManaOption, ManaType, SpendOn } from '@/protocol/generated'
import { countedOptions, payOpening } from './payOpening'
import type { OptionsOf } from './types'

const DINOSAURS: SpendOn = { Spell: { types: ['Creature'], subtypes: ['Dinosaur'] } }

/** A source whose tap makes one `mana`, and one more from a trigger that may be spent on `only`. */
const doubled = (object: number, mana: ManaType, only?: SpendOn[]): ManaOption => ({
  source: { object, ability: 0 },
  produces: mana,
  ...(only === undefined ? { count: 2 } : { r120_restricted: [{ mana: [mana], only }] }),
})

function paying(generic: number, sources: ManaOption[]): OptionsOf<'PayMana'> {
  return {
    spell: 99,
    cost: [{ Generic: generic }, { Colored: 'Green' }],
    pool: { counts: [0, 0, 0, 0, 0, 0] },
    sources,
    life: 20,
    max_life: 0,
    auto_available: true,
    can_cancel: true,
    spend: { kind: 'Spell', traits: { types: 4, subtypes: ['Dinosaur'] } },
    proposal: { pool: [], taps: sources.map(({ source }) => source), life: 0 },
  } as unknown as OptionsOf<'PayMana'>
}

describe('the payment the game proposes', () => {
  it.each([
    ['two sources that make two', 3, [doubled(1, 'Green'), doubled(2, 'White')], 2],
    ['mana a trigger adds that pays for anything', 3, [doubled(1, 'Green'), doubled(2, 'White', [])], 2],
    ['the same of every source', 5, [1, 2, 3].map((id) => doubled(id, 'Green', [])), 3],
    ['mana a trigger adds for what is cast', 3, [doubled(1, 'Green', [DINOSAURS]), doubled(2, 'Red')], 2],
    // The trigger's mana may not be spent here, so the tap pays one.
    [
      'mana a trigger adds for upkeeps alone',
      2,
      [doubled(1, 'Green'), doubled(2, 'Blue', ['CumulativeUpkeep'])],
      2,
    ],
  ])('opens laid out with %s', (_name, generic, sources, taps) => {
    const { whole, paying: now } = payOpening(paying(generic, sources))
    expect(whole?.spends).toHaveLength(taps)
    expect(now.proposed).toBe(true)
  })

  it('leaves options without such mana as they came and reads each once', () => {
    const plain = paying(3, [doubled(1, 'Green'), doubled(2, 'White')])
    expect(countedOptions(plain)).toBe(plain)
    const more = paying(3, [doubled(1, 'Green', []), doubled(2, 'White')])
    expect(countedOptions(more)).toBe(countedOptions(more))
    expect(countedOptions(countedOptions(more))).toBe(countedOptions(more))
  })
})
