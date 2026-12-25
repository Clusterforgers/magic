/**
 * The payments of the dev table with every kind of mana source: `?prompt=pay-sources` (a Sol Ring, a Signet, a
 * Treasure, a Command Tower, a bounce land and the fixture's basic lands) and `?prompt=pay-marks` (sources whose chips
 * carry marks: restricted mana, life, energy, another permanent tapped, and green mana kept in the pool to the end of
 * the turn), and `?prompt=pay-lotus` (paying {1} with a Gilded Lotus of three mana in each colour, a Command Tower and
 * Sol Ring: rows of many options of several pips, and an overpayment whose extra mana floats; `pay-lotus-six` pays {6}),
 * `?prompt=pay-creature-land` (a payment that needs Mutavault),
 * and `?prompt=pay-crowd` (60 more sources of every kind) and `pay-crowd-120`, a crowded board that must stay quick.
 */
import type { PendingDecision } from '@/play/store'
import type {
  ManaCost,
  ManaOption,
  ManaPool,
  ManaType,
  ManaWayView,
  ObjectId,
  ObjectView,
  PayOptions,
} from '@/protocol/generated'
import { madeByOption } from '../manaMade'
import type { Fixture } from './fixture'
import { withProposal } from './payProposal'

const COLOURS: readonly ManaType[] = ['White', 'Blue', 'Black', 'Red', 'Green']

/** A permanent added to the viewer's battlefield, with the words of its mana ability and the options it offers. */
interface Source {
  name: string
  types: ObjectView['types']
  subtypes: ObjectView['subtypes']
  cost: string
  effect: string
  /** The options of the ability, for the object with this id; `creatures` are the viewer's untapped creatures. */
  options: (object: ObjectId, creatures: readonly ObjectId[]) => ManaOption[]
}

const one = (object: ObjectId, ability: number, produces: ManaType): ManaOption => ({
  source: { object, ability },
  produces,
})

/** The way of the view's mana ability (`ActivatedView.ways`) that stands for an option. */
const wayOf = (option: ManaOption): ManaWayView => ({
  mana: madeByOption(option),
  ...(option.cost === undefined ? {} : { cost: option.cost }),
  ...(option.sacrifice === true ? { sacrifice: true } : {}),
})

/** One option for each colour, as a source of any colour offers them. */
const anyColour = (object: ObjectId, extra: Partial<ManaOption> = {}, first = 0): ManaOption[] =>
  COLOURS.map((colour, index) => ({ ...one(object, first + index, colour), ...extra }))

const SIGNET_COST: ManaCost = [{ Generic: 1 }]

/** The sources of `pay-sources`: Sol Ring is the fixture's own when it has an untapped one. */
const ADDED: readonly Source[] = [
  {
    name: 'Orzhov Signet',
    types: ['Artifact'],
    subtypes: [],
    cost: '{1}, {T}',
    effect: 'Add {W}{B}.',
    options: (object) => [{ ...one(object, 0, 'White'), also: ['Black'], cost: SIGNET_COST }],
  },
  {
    name: 'Treasure',
    types: ['Artifact'],
    subtypes: ['Treasure'],
    cost: '{T}, Sacrifice this artifact',
    effect: 'Add one mana of any color.',
    options: (object) => anyColour(object, { sacrifice: true }),
  },
  {
    name: 'Command Tower',
    types: ['Land'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add one mana of any color.',
    options: (object) => anyColour(object),
  },
  {
    name: 'Azorius Chancery',
    types: ['Land'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add {W}{U}.',
    options: (object) => [{ ...one(object, 0, 'White'), also: ['Blue'] }],
  },
  {
    name: 'Sol Ring',
    types: ['Artifact'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add {C}{C}.',
    options: (object) => [{ ...one(object, 0, 'Colorless'), count: 2 }],
  },
]

/** The sources of `pay-marks`: each chip carries a mark. */
const MARKED: readonly Source[] = [
  {
    name: 'Ancient Ziggurat',
    types: ['Land'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add one mana of any color. Spend this mana only to cast a creature spell.',
    options: (object) => anyColour(object, { only: [{ Spell: { types: ['Creature'] } }] }),
  },
  {
    name: 'Mana Confluence',
    types: ['Land'],
    subtypes: [],
    cost: '{T}, Pay 1 life',
    effect: 'Add one mana of any color.',
    options: (object) => anyColour(object, { life: 1, extra: true }),
  },
  {
    name: 'Aether Hub',
    types: ['Land'],
    subtypes: [],
    cost: '{T}, Pay {E}',
    effect: 'Add one mana of any color.',
    options: (object) => [
      one(object, 0, 'Colorless'),
      ...anyColour(object, { energy: 1, energy_held: 2 }, 1),
    ],
  },
  {
    name: 'Springleaf Drum',
    types: ['Artifact'],
    subtypes: [],
    cost: '{T}, Tap an untapped creature you control',
    effect: 'Add one mana of any color.',
    options: (object, creatures) => anyColour(object, { takes: [{ count: 1, from: [...creatures] }] }),
  },
]

/** The sources of `pay-lotus`: five options of three pips beside five of one pip, and Sol Ring. */
const LOTUS: readonly Source[] = [
  {
    name: 'Gilded Lotus',
    types: ['Artifact'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add three mana of any one color.',
    options: (object) => anyColour(object, { count: 3 }),
  },
  ...ADDED.filter((source) => source.name === 'Command Tower' || source.name === 'Sol Ring'),
]

const land = (name: string, produces: ManaType): Source => ({
  name,
  types: ['Land'],
  subtypes: [],
  cost: '{T}',
  effect: `Add one ${produces.toLowerCase()} mana.`,
  options: (object) => [one(object, 0, produces)],
})

/** The sources of `pay-creature-land`: a land that is more than its mana, which the payment needs. */
const VILLAGE: readonly Source[] = [
  {
    name: 'Mutavault',
    types: ['Land'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add {C}.',
    options: (object) => [{ ...one(object, 0, 'Colorless'), other_use: true }],
  },
]

/** The kinds of source of a crowded board, in the order they repeat. */
const CROWD_KINDS: readonly Source[] = [
  land('Plains', 'White'),
  land('Island', 'Blue'),
  land('Swamp', 'Black'),
  land('Mountain', 'Red'),
  land('Forest', 'Green'),
  {
    name: 'Breeding Pool',
    types: ['Land'],
    subtypes: [],
    cost: '{T}',
    effect: 'Add {G} or {U}.',
    options: (object) => [one(object, 0, 'Green'), one(object, 1, 'Blue')],
  },
  ...ADDED,
  {
    name: 'Mystic Gate',
    types: ['Land'],
    subtypes: [],
    cost: '{W/U}, {T}',
    effect: 'Add {W}{W}, {W}{U}, or {U}{U}.',
    options: (object) =>
      (
        [
          ['White', 'White'],
          ['White', 'Blue'],
          ['Blue', 'Blue'],
        ] as const
      ).map(([first, second], ability) => ({
        ...one(object, ability, first),
        also: [second],
        cost: [{ Hybrid: ['White', 'Blue'] }],
      })),
  },
  {
    name: 'Cabal Coffers',
    types: ['Land'],
    subtypes: [],
    cost: '{2}, {T}',
    effect: 'Add {B} for each Swamp you control.',
    options: (object) => [{ ...one(object, 0, 'Black'), count: 4, cost: [{ Generic: 2 }] }],
  },
  ...MARKED.filter((source) => source.name === 'Ancient Ziggurat'),
  land('Forest', 'Green'),
  land('Plains', 'White'),
]

/** `count` sources of a crowded board: basic and dual lands, rocks, Treasures, filter lands, Cabal Coffers, creature-only mana. */
const crowdOf = (count: number): Source[] =>
  Array.from({ length: count }, (_, at) => CROWD_KINDS[at % CROWD_KINDS.length] ?? land('Forest', 'Green'))

const FRESH = { tapped: false, damage: 0, summoning_sick: false }

const ownBattlefield = (view: Fixture['view']): ObjectView[] =>
  view.objects.filter((object) => object.zone === 'Battlefield' && object.controller === view.viewer)

const creaturesOf = (view: Fixture['view']): ObjectId[] =>
  ownBattlefield(view)
    .filter((object) => object.types.includes('Creature') && object.permanent?.tapped === false)
    .map((object) => object.id)

/**
 * The moment: the viewer's permanents are untapped and `list` is on their battlefield (the fixture's own Sol Ring kept,
 * unless `all` adds every listed source).
 */
const tableWith =
  (list: readonly Source[], all = false) =>
  (fixture: Fixture): Fixture => {
    const { view } = fixture
    const own = new Set(ownBattlefield(view).map((object) => object.id))
    const objects = view.objects.map((object) =>
      own.has(object.id) && object.permanent !== null
        ? { ...object, permanent: { ...object.permanent, tapped: false } }
        : object,
    )
    const had = new Set(ownBattlefield(view).map((object) => object.name))
    const creatures = creaturesOf({ ...view, objects })
    let next = Math.max(...view.objects.map((object) => object.id)) + 1
    const added = list
      .filter((source) => all || !had.has(source.name))
      .map((source): ObjectView => {
        const id = next
        next += 1
        return {
          id,
          owner: view.viewer,
          controller: view.viewer,
          zone: 'Battlefield',
          name: source.name,
          mana_cost: null,
          supertypes: [],
          types: source.types,
          subtypes: source.subtypes,
          colors: [],
          power: null,
          toughness: null,
          abilities: [],
          permanent: { ...FRESH },
          activated: [
            {
              cost: source.cost,
              effect: source.effect,
              mana: true,
              ways: source.options(id, creatures).map(wayOf),
            },
          ],
        }
      })
    const cards = [...(view.battlefield.cards ?? []), ...added.map((object) => object.id)]
    return {
      ...fixture,
      view: {
        ...view,
        objects: [...objects, ...added],
        battlefield: { ...view.battlefield, count: cards.length, cards },
      },
    }
  }

const CREATURE_SPELL = 1 << 2

/** Paying for Selesnya Evangel with `list` and two basic lands: every option of every untapped one of them. */
const payWith =
  (list: readonly Source[], pool?: (held: ManaPool) => ManaPool, price?: ManaCost) =>
  (fixture: Fixture): PendingDecision => {
    const { view } = fixture
    const viewer = view.viewer
    const spell = view.objects.find((object) => object.name === 'Selesnya Evangel' && object.owner === viewer)
    // The listed sources and two basic lands: a payment search over every land of the fixture is slow to draw.
    const listed = (object: ObjectView): Source | undefined =>
      list.find((source) => source.name === object.name)
    const basics = ownBattlefield(view)
      .filter((object) => listed(object) === undefined && object.types.includes('Land'))
      .slice(0, 2)
    const creatures = creaturesOf(view)
    const offered = ownBattlefield(view).filter(
      (object) => listed(object) !== undefined || basics.includes(object),
    )
    const sources = offered.flatMap((object): ManaOption[] => {
      const added = listed(object)
      if (added !== undefined) return added.options(object.id, creatures)
      return object.abilities.flatMap((ability, index): ManaOption[] =>
        'Mana' in ability ? [one(object.id, index, ability.Mana.produces)] : [],
      )
    })
    const held = view.players[viewer]?.mana ?? { counts: [0, 0, 0, 0, 0, 0] }
    const options: PayOptions = {
      spell: spell?.id ?? 0,
      cost: price ?? spell?.mana_cost ?? [{ Generic: 2 }, { Colored: 'White' }, { Colored: 'Green' }],
      pool: pool === undefined ? held : pool(held),
      sources: sources.filter((option) => {
        const object = view.objects.find((other) => other.id === option.source.object)
        return object?.permanent?.tapped === false
      }),
      auto_available: true,
      can_cancel: true,
      life: view.players[viewer]?.life ?? 20,
      max_life: 0,
      spend: { kind: 'Spell', traits: { types: CREATURE_SPELL, colors: 2 } },
    }
    return { id: 1, decision: { player: viewer, kind: { PayMana: withProposal(options) } } }
  }

/** One green of the pool lasts to the end of the turn (an Omnath's), so it is marked kept. */
const keptGreen = (held: ManaPool): ManaPool => {
  const counts: ManaPool['counts'] = [...held.counts]
  counts[4] = Math.max(counts[4], 1)
  return { ...held, counts, kept: { combat_end: [0, 0, 0, 0, 0, 0], turn_end: [0, 0, 0, 0, 1, 0] } }
}

/** The table of `pay-sources`. */
export const paySourcesTable = tableWith(ADDED)
/** Paying for Selesnya Evangel with the sources of `pay-sources`. */
export const paySources = payWith(ADDED)
/** The table of `pay-marks`. */
export const payMarksTable = tableWith(MARKED)
/** Paying for Selesnya Evangel with the marked sources, and green kept in the pool. */
export const payMarks = payWith(MARKED, keptGreen)
/** The table of `pay-lotus`. */
export const payLotusTable = tableWith(LOTUS)
/** Paying {1} with Gilded Lotus, a Command Tower, Sol Ring and two basic lands. */
export const payLotus = payWith(LOTUS, undefined, [{ Generic: 1 }])
/** Paying {6} with the sources of `pay-lotus`: the Lotus fits without floating mana. */
export const payLotusSix = payWith(LOTUS, undefined, [{ Generic: 6 }])
/** The table of `pay-crowd`: 60 more mana sources of every kind. */
export const payCrowdTable = tableWith(crowdOf(60), true)
/** The table of `pay-crowd-120`: 120 more mana sources. */
export const payCrowdHugeTable = tableWith(crowdOf(120), true)
/** Paying for Selesnya Evangel with the 60 sources of `pay-crowd` and the fixture's lands of their names. */
export const payCrowd = payWith(crowdOf(60))
/** Paying for Selesnya Evangel with the 120 sources of `pay-crowd-120`. */
export const payCrowdHuge = payWith(crowdOf(120))
export const payCreatureLandTable = tableWith(VILLAGE)
export const payCreatureLand = payWith(VILLAGE, () => ({ counts: [0, 0, 0, 0, 0, 0] }), [{ Generic: 3 }])
