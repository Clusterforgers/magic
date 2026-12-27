/** Goal: what a source gives is read the same from a payment option (Sol Ring, a basic land, a source of any colour, a bounce land, a Signet, a Treasure, a choice of two colours) and from the ways the view sends for a mana ability (a count by a condition, a chosen colour, an extra cost, an untapped use), and a card shows a tap's mana only while the seat may tap it. */
import { describe, expect, it } from 'vitest'
import type { ActivatedView, ManaOption, ManaType, ManaWayView, ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { cost, manaOfLetter } from '@/test-utils/mana'
import { manaLetter } from './cardModel'
import { buildFixture } from './dev/fixture'
import {
  givesOfOptions,
  madeByOption,
  makersOf,
  manaAbilitiesOf,
  madeCost,
  tapMark,
  tapsFor,
} from './manaMade'
import { madeByWords, madeWords } from './ManaMade'

const option = (letter: string, extra: Partial<ManaOption> = {}, ability = 0): ManaOption => ({
  source: { object: 1, ability },
  produces: manaOfLetter(letter),
  ...extra,
})
const anyOf = (extra: Partial<ManaOption> = {}): ManaOption[] =>
  [...'WUBRG'].map((letter, ability) => option(letter, extra, ability))
const letters = (made: readonly ManaType[]): string => made.map(manaLetter).join('')

describe('givesOfOptions', () => {
  it.each<[string, ManaOption[], { any: boolean; ways: string[]; cost: string; sacrifice: boolean }]>([
    ['a basic land is one mana', [option('G')], { any: false, ways: ['G'], cost: '', sacrifice: false }],
    [
      'Sol Ring is two colourless',
      [option('C', { count: 2 })],
      { any: false, ways: ['CC'], cost: '', sacrifice: false },
    ],
    [
      'a bounce land is both of its mana',
      [option('W', { also: ['Blue'] })],
      { any: false, ways: ['WU'], cost: '', sacrifice: false },
    ],
    [
      'a Signet is its cost, then both mana',
      [option('W', { also: ['Black'], cost: cost('{1}') })],
      { any: false, ways: ['WB'], cost: '{1}', sacrifice: false },
    ],
    [
      'a source with an option for each colour is any colour',
      anyOf(),
      { any: true, ways: [], cost: '', sacrifice: false },
    ],
    [
      'a Treasure is any colour and is sacrificed',
      anyOf({ sacrifice: true }),
      { any: true, ways: [], cost: '', sacrifice: true },
    ],
    [
      'two colours are listed, not any',
      [option('R', {}, 0), option('W', {}, 1)],
      { any: false, ways: ['R', 'W'], cost: '', sacrifice: false },
    ],
    [
      'four colours are listed, not any',
      [...'WUBR'].map((letter, at) => option(letter, {}, at)),
      { any: false, ways: ['W', 'U', 'B', 'R'], cost: '', sacrifice: false },
    ],
    [
      'two abilities of one colour are one way',
      [option('G', {}, 0), option('G', {}, 1)],
      { any: false, ways: ['G'], cost: '', sacrifice: false },
    ],
  ])('%s', (_name, options, expected) => {
    const gives = givesOfOptions(options)
    expect(gives.any).toBe(expected.any)
    expect(gives.ways.map((way) => letters(way.made))).toEqual(expected.ways)
    expect(gives.cost).toEqual(cost(expected.cost))
    expect(gives.sacrifice).toBe(expected.sacrifice)
  })

  it('writes mana as the symbols of a cost', () => {
    expect(madeCost(['Colorless', 'Colorless', 'Green'])).toEqual(cost('{C}{C}{G}'))
  })
})

const fixture = buildFixture({ seats: 2 })
const land = must(
  fixture.view.objects.find(
    (object) => object.zone === 'Battlefield' && object.controller === 0 && object.types.includes('Land'),
  ),
)
/** A mana ability with its ways in short: `WU +1 sac free` adds {W}{U}, costs {1}, sacrifices and does not tap. */
const manaAbility = (...ways: string[]): ActivatedView => ({
  cost: '',
  effect: '',
  mana: true,
  ways: ways.map((short): ManaWayView => {
    const [made = '', ...flags] = short.split(' ')
    const generic = flags.find((flag) => flag.startsWith('+'))
    return {
      mana: [...made].map(manaOfLetter),
      ...(generic === undefined ? {} : { cost: [{ Generic: Number(generic.slice(1)) }] }),
      ...(flags.includes('sac') ? { sacrifice: true } : {}),
      ...(flags.includes('free') ? { tapless: true } : {}),
    }
  }),
})
const permanent = (change: Partial<ObjectView>): ObjectView => ({
  ...land,
  permanent: { tapped: false, damage: 0, summoning_sick: false },
  ...change,
})

describe('manaAbilitiesOf reads the ways of an activated mana ability', () => {
  it.each<[string, string[], string, boolean, boolean]>([
    ['one mana', ['G'], 'G', false, true],
    ['two at once', ['CC'], 'CC', false, true],
    ['a count by a condition', ['GGGGG'], 'GGGGG', false, true],
    ['a choice of two', ['W', 'U'], 'W/U', false, true],
    ['a chosen colour', ['R'], 'R', false, true],
    ['a Signet', ['WB +1'], 'WB', false, true],
    ['any colour', ['W', 'U', 'B', 'R', 'G'], 'any', false, true],
    ['a Treasure', ['W sac', 'U sac', 'B sac', 'R sac', 'G sac'], 'any', true, true],
    ['a use that does not tap', ['G +1 free'], 'G', false, false],
  ])('%s', (_name, ways, shown, sacrifice, taps) => {
    const [ability] = manaAbilitiesOf(permanent({ activated: [manaAbility(...ways)] }))
    const gives = must(ability).gives
    expect(gives.any ? 'any' : gives.ways.map((way) => letters(way.made)).join('/')).toBe(shown)
    expect(gives.sacrifice).toBe(sacrifice)
    expect(must(ability).taps).toBe(taps)
  })

  it('carries the mana a use costs', () => {
    const [ability] = manaAbilitiesOf(permanent({ activated: [manaAbility('WB +1')] }))
    expect(must(ability).gives.cost).toEqual([{ Generic: 1 }])
  })

  it.each<[string, ActivatedView]>([
    ['a mana ability that cannot be used now', manaAbility()],
    ['an ability that is not a mana ability', { cost: '{T}', effect: 'Add {G}.' }],
  ])('leaves out %s', (_name, entry) => {
    expect(manaAbilitiesOf(permanent({ activated: [entry] }))).toEqual([])
  })

  it('falls back to the printed abilities while the view lists no activated ones', () => {
    const [ability] = manaAbilitiesOf(permanent({ abilities: [{ Mana: { produces: 'Red' } }] }))
    expect(must(ability).gives.ways.map((way) => letters(way.made))).toEqual(['R'])
  })
})

describe('tapMark marks what gives other than one mana, whoever holds it', () => {
  const ring = { activated: [manaAbility('CC')] }
  const tapped = { tapped: true, damage: 0, summoning_sick: false }
  const sick = { tapped: false, damage: 0, summoning_sick: true }
  it.each<[string, Partial<ObjectView>, string | null]>([
    ['two of a kind', ring, '2 Colorless'],
    ['one mana', { activated: [manaAbility('G')] }, null],
    ['one of several kinds', { activated: [manaAbility('W', 'U')] }, null],
    ['two of either kind', { activated: [manaAbility('WW', 'UU')] }, '2 White,Blue'],
    ['the most of several abilities', { activated: [manaAbility('C'), manaAbility('GG')] }, '2 Green'],
    ['two for one, as a filter land', { activated: [manaAbility('WU +1')] }, null],
    ['none now', { activated: [manaAbility('')] }, '0 '],
    ["another seat's", { ...ring, controller: 1 }, '2 Colorless'],
    ['a tapped one', { ...ring, permanent: tapped }, null],
    ['one in a hand', { ...ring, zone: { Hand: 0 }, permanent: null }, null],
    ['a face-down permanent', { ...ring, face_down: true }, null],
    ['a creature that came this turn', { ...ring, types: ['Creature'], permanent: sick }, null],
    ['a land that came this turn', { ...ring, permanent: sick }, '2 Colorless'],
    ['no mana ability', { activated: [], abilities: [] }, null],
    ['an ability that does not tap', { activated: [manaAbility('CC sac free')] }, null],
  ])('%s', (_name, change, said) => {
    const mark = tapMark(permanent({ controller: 0, ...change }))
    expect(mark === null ? null : `${mark.most} ${mark.kinds.join()}`).toBe(said)
  })
})

describe('makersOf says whose the mana is', () => {
  const by = [{ name: 'Overflowing Mana', more: 1 }]
  it.each<[string, string, { name: string; more: number }[] | undefined, string | null]>([
    ['its own', 'GG', undefined, null],
    ['one of each', 'GG', by, 'One of its own, one by Overflowing Mana'],
    [
      'three makers',
      'GGGG',
      [...by, { name: 'Wild Growth', more: 2 }],
      'One of its own, one by Overflowing Mana, two by Wild Growth',
    ],
    [
      'one that takes',
      'C',
      [{ name: 'Damping Sphere', more: -1 }],
      'Two of its own, one less by Damping Sphere',
    ],
  ])('%s', (_name, made, others, words) => {
    const ability = manaAbility(made)
    const [way] = must(ability.ways)
    const entry = { ...ability, ways: [{ ...must(way), ...(others === undefined ? {} : { by: others }) }] }
    const found = makersOf(permanent({ activated: [entry] }))
    expect(found === null ? null : madeByWords(found)).toBe(words)
  })
})

describe('any color in more than one mana', () => {
  it.each<[string, string[], string]>([
    ['one', ['W', 'U', 'B', 'R', 'G'], 'one mana of any color'],
    ['doubled', ['WW', 'UU', 'BB', 'RR', 'GG'], 'two mana of any one color'],
    ['with a green one', ['WG', 'UG', 'BG', 'RG', 'GG'], 'one mana of any color and green'],
  ])('%s', (_name, ways, words) => {
    const gives = must(tapsFor(permanent({ activated: [manaAbility(...ways)] })))
    expect(gives.any).toBe(true)
    expect(madeWords(gives)).toBe(words)
  })
})

describe('madeByOption', () => {
  it("adds a tap's restricted extra after its own mana (Snowfall)", () => {
    const option: ManaOption = {
      source: { object: 3, ability: 0 },
      produces: 'Blue',
      r120_restricted: [{ mana: ['Blue', 'Blue'], only: ['CumulativeUpkeep'] }],
    }
    expect(madeByOption(option)).toEqual(['Blue', 'Blue', 'Blue'])
    expect(madeByOption({ source: { object: 3, ability: 0 }, produces: 'Blue' })).toEqual(['Blue'])
  })
})
