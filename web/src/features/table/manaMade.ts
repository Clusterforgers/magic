/**
 * What a source of mana gives, as one shape for the payment prompt (a `ManaOption`) and for a card on the table (the
 * ways of its mana abilities in `ObjectView.activated`): the mana of each way a use can go, what a use costs and whether
 * it sacrifices.
 */
import { costValue } from './manaSymbols'
import type {
  ManaCost,
  ManaOption,
  ManaSourceView,
  ManaSymbol,
  ManaType,
  ManaWayView,
  ObjectView,
} from '@/protocol/generated'

/** The five colours as a pool counts them. */
export const COLOURS: readonly ManaType[] = ['White', 'Blue', 'Black', 'Red', 'Green']

/** The kinds in the order of `ManaPool.counts` on the wire. */
export const KINDS: readonly ManaType[] = [...COLOURS, 'Colorless']

/** One way a use of a source can go: the mana it makes in order, and what it takes. */
export interface Way {
  made: readonly ManaType[]
  /** Mana the use costs (a Signet's `{1}`); empty for none. */
  cost: ManaCost
  /** True when the use sacrifices its source (a Treasure). */
  sacrifice: boolean
  /** What others add to it, whose mana `made` holds already; left out while it is all the source's own. */
  by?: readonly ManaSourceView[]
}

/** What a source gives: mana of any one colour, or the listed ways. */
export interface Gives {
  any: boolean
  /** How much of the colour chosen, with what comes beside it whatever the choice; left out for one mana alone. */
  each?: { times: number; beside: readonly ManaType[] }
  ways: readonly Way[]
  cost: ManaCost
  sacrifice: boolean
}

const SYMBOL_OF: Record<ManaType, ManaSymbol> = {
  White: { Colored: 'White' },
  Blue: { Colored: 'Blue' },
  Black: { Colored: 'Black' },
  Red: { Colored: 'Red' },
  Green: { Colored: 'Green' },
  Colorless: 'Colorless',
}

/** Mana as the symbols of a cost, so the cost pips draw it: `[White, Colorless]` is `{W}{C}`. */
export function madeCost(made: readonly ManaType[]): ManaCost {
  return made.map((mana) => SYMBOL_OF[mana])
}

/** The mana one use of the option makes: `count` of what it produces (Sol Ring: two), then what `also` adds, then the
 * restricted extra a triggered mana ability adds to the tap (Snowfall). */
export function madeByOption(option: ManaOption): ManaType[] {
  return [
    ...Array.from({ length: option.count ?? 1 }, () => option.produces),
    ...(option.also ?? []),
    ...(option.r120_restricted ?? []).flatMap((part) => part.mana),
  ]
}

const keyOf = (way: Way): string =>
  `${way.made.join('')}|${JSON.stringify(way.cost)}|${way.sacrifice ? 's' : ''}`

/** The distinct ways, in order of first appearance. */
function distinct(ways: readonly Way[]): Way[] {
  const seen = new Set<string>()
  return ways.filter((way) => {
    const key = keyOf(way)
    if (seen.has(key)) return false
    seen.add(key)
    return true
  })
}

/** `made` without `times` of `colour`, in a fixed order; null when it holds fewer. */
function without(made: readonly ManaType[], colour: ManaType, times: number): ManaType[] | null {
  const others = made.filter((mana) => mana !== colour)
  const left = made.length - others.length - times
  if (left < 0) return null
  return [...others, ...Array.from({ length: left }, () => colour)].sort()
}

/**
 * How the ways make any colour: a way for each of the five with the same number of it and the same mana beside it
 * (Command Tower one, a doubled one two, an enchanted one one and `{G}`); null when they do not.
 */
function anyOf(ways: readonly Way[]): { times: number; beside: readonly ManaType[] } | null {
  if (ways.length !== COLOURS.length) return null
  const size = ways[0]?.made.length ?? 0
  for (let times = 1; times <= size; times += 1) {
    const [first, ...others] = COLOURS.map((colour) => {
      const found = ways
        .map((way) => without(way.made, colour, times))
        .filter((beside) => beside !== null && beside.length === size - times)
      return new Set(found.map((beside) => (beside ?? []).join()))
    })
    const shared = [...(first ?? [])].find((beside) => others.every((set) => set.has(beside)))
    if (shared !== undefined) return { times, beside: shared === '' ? [] : (shared.split(',') as ManaType[]) }
  }
  return null
}

/** The part of `Gives` that says any colour: `each` only where it is more than one mana alone. */
function anyColour(ways: readonly Way[]): Pick<Gives, 'any' | 'each'> {
  const each = ways.length > 1 ? anyOf(ways) : null
  if (each === null) return { any: coversColours(ways) }
  return each.times === 1 && each.beside.length === 0 ? { any: true } : { any: true, each }
}

/** True when some ways are one mana each and between them make every colour: the source makes one of any colour. */
function coversColours(ways: readonly Way[]): boolean {
  return COLOURS.every((colour) => ways.some((way) => way.made.length === 1 && way.made[0] === colour))
}

/** What the options of one permanent give; a source with an option for each colour gives one mana of any colour. */
export function givesOfOptions(options: readonly ManaOption[]): Gives {
  return givesOfWays(
    options.map((option) => ({
      made: madeByOption(option),
      cost: option.cost ?? [],
      sacrifice: option.sacrifice === true,
    })),
  )
}

/** One way of a mana ability as the view sends it (`ActivatedView.ways`). */
export function wayOfView(way: ManaWayView): Way {
  return {
    made: way.mana,
    cost: way.cost ?? [],
    sacrifice: way.sacrifice === true,
    ...(way.by === undefined ? {} : { by: way.by }),
  }
}

/** What the ways of one ability give; a way for each colour gives one mana of any colour. */
function givesOfWays(all: readonly Way[]): Gives {
  const ways = distinct(all)
  const any = anyColour(ways)
  const [first] = ways
  return {
    ...any,
    ways: any.any ? [] : ways,
    cost: first?.cost ?? [],
    sacrifice: first?.sacrifice ?? false,
  }
}

/** A mana ability of an object as the strip and the preview read it. */
export interface Ability {
  gives: Gives
  /** True when using it taps its source. */
  taps: boolean
}

/**
 * The mana abilities of an object that its controller can use now, from the ways of `activated` or else the printed
 * ones.
 */
export function manaAbilitiesOf(object: ObjectView): Ability[] {
  const listed = object.activated
  if (listed !== undefined) {
    return listed.flatMap((entry): Ability[] => {
      const [first] = entry.ways ?? []
      if (entry.mana !== true || first === undefined) return []
      return [{ taps: first.tapless !== true, gives: givesOfWays((entry.ways ?? []).map(wayOfView)) }]
    })
  }
  return object.abilities.flatMap((ability): Ability[] =>
    'Mana' in ability
      ? [
          {
            taps: true,
            gives: {
              any: false,
              ways: [{ made: [ability.Mana.produces], cost: [], sacrifice: false }],
              cost: [],
              sacrifice: false,
            },
          },
        ]
      : [],
  )
}

/** All the abilities folded into one: any colour if one ability gives it, else every way, once. */
export function foldGives(abilities: readonly Ability[]): Gives | null {
  const [first] = abilities
  if (first === undefined) return null
  const ways = distinct(abilities.flatMap((ability) => ability.gives.ways))
  const some = abilities.find((ability) => ability.gives.any)?.gives
  return {
    ...(some === undefined
      ? anyColour(ways)
      : { any: true, ...(some.each === undefined ? {} : { each: some.each }) }),
    ways,
    cost: first.gives.cost,
    sacrifice: first.gives.sacrifice,
  }
}

/** The ways a tap of a permanent on the table can go, mana abilities that leave it untapped apart. */
function tapWays(object: ObjectView): Way[] {
  if (object.activated === undefined)
    return manaAbilitiesOf(object).flatMap((ability) => (ability.taps ? ability.gives.ways : []))
  return object.activated
    .filter((entry) => entry.mana === true)
    .flatMap((entry) => entry.ways ?? [])
    .filter((way) => way.tapless !== true)
    .map(wayOfView)
}

/** The most mana a tap leaves in the pool, each way less the mana it costs (a filter land makes one). */
const netOf = (way: Way): number => way.made.length - costValue(way.cost)

/** The most mana one tap of a permanent gives, and the kinds it can be. */
export interface TapYield {
  most: number
  kinds: readonly ManaType[]
}

/** What a tap of an untapped permanent gives now, whoever holds it; null for a card nobody can tap for mana now. */
export function tapYield(object: ObjectView): TapYield | null {
  const permanent = object.permanent
  if (permanent === null || object.zone !== 'Battlefield' || object.face_down === true) return null
  if (permanent.tapped || (permanent.summoning_sick && object.types.includes('Creature'))) return null
  const ways = tapWays(object)
  if (ways.length === 0) return null
  const most = Math.max(...ways.map(netOf))
  const best = ways.filter((way) => netOf(way) === most)
  return {
    most: Math.max(0, most),
    kinds: KINDS.filter((kind) => best.some((way) => way.made.includes(kind))),
  }
}

/** What the mark on a permanent says: a tap that gives other than one mana; null for any other card. */
export function tapMark(object: ObjectView): TapYield | null {
  const gives = tapYield(object)
  return gives?.most === 1 ? null : gives
}

/** Who has a part in the mana of one use: the source's own first, then each that adds to it or takes from it. */
export interface MadeBy {
  own: number
  others: readonly { name: string; more: number }[]
}

/** Who makes the mana of the fullest way of a tap; null while it is all the source's own. */
export function makersOf(object: ObjectView): MadeBy | null {
  const [way] = tapWays(object)
    .filter((one) => one.by !== undefined)
    .sort((a, b) => b.made.length - a.made.length)
  if (way?.by === undefined) return null
  const others = way.by.map(({ name, more }) => ({ name, more }))
  return { own: way.made.length - others.reduce((sum, { more }) => sum + more, 0), others }
}

/** What a tap of a permanent on the battlefield gives, whoever may tap it, for the preview; null for a card that taps for nothing. */
export function tapsFor(object: ObjectView): Gives | null {
  if (object.zone !== 'Battlefield') return null
  const gives = foldGives(manaAbilitiesOf(object).filter((ability) => ability.taps))
  return gives === null || (!gives.any && gives.ways.length === 0) ? null : gives
}
