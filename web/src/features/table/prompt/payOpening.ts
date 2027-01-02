/** What a payment opens with (`kinds/PayMana.tsx`), pure, so the decision brings its card marks (`opening.ts`). */
import type { ManaOption, ObjectId } from '@/protocol/generated'
import { dearerByLife, fittingOptions, fromPayment, optionKey } from './payment'
import type { LifeSymbols, Reach, Spend, Whole } from './payment'
import { takenInstead } from './paySwap'
import { manaByPermanent } from './priorityText'
import { spendAllows } from './spendRules'
import type { OptionsOf } from './types'

type PayManaOptions = OptionsOf<'PayMana'>

/** No source pressed instead of a laid out one. */
export const NONE_PICKED: ReadonlySet<Spend> = new Set()

/** A payment being made: what it spends, the symbols life pays, and the sources pressed instead of laid out ones. */
export interface Paying {
  spends: readonly Spend[]
  life: LifeSymbols
  /** The game's payment stands as it was laid out. */
  proposed: boolean
  picked: ReadonlySet<Spend>
}

/** The parts of a payment's options every step reads. */
export interface PayBase {
  /** The mana abilities on offer by permanent. */
  byPermanent: ReadonlyMap<ObjectId, readonly ManaOption[]>
  /** The restricted floating mana that may pay. */
  inPool: readonly Spend[]
  /** What convoke, improvise and delve offer. */
  pieces: readonly Spend[]
  reach: Reach
}

/** The parts of `options` every step of the payment reads. */
function baseOf(options: PayManaOptions): PayBase {
  const inPool = (options.pool.restricted ?? []).flatMap((restricted, index): Spend[] =>
    spendAllows(options.spend, restricted.only) ? [{ kind: 'restricted', index, restricted }] : [],
  )
  const pieces = [
    ...(options.convoke ?? []).flatMap((one): Spend[] => [
      { kind: 'convoke', creature: one.creature, pays: null },
      ...one.colors.map((color): Spend => ({ kind: 'convoke', creature: one.creature, pays: color })),
    ]),
    ...(options.improvise ?? []).map((artifact): Spend => ({ kind: 'improvise', artifact })),
    ...(options.delve ?? []).map((card): Spend => ({ kind: 'delve', card })),
  ]
  return {
    byPermanent: manaByPermanent(options.sources),
    inPool,
    pieces,
    reach: {
      sources: options.sources,
      maxLife: options.max_life,
      spend: options.spend,
      extras: [...inPool, ...pieces],
      ...(options.improvise_most === undefined ? {} : { improviseMost: options.improvise_most }),
    },
  }
}

/** While the game's payment stands, the sources that could be tapped instead of one of its own, each with its abilities that fit. */
export function insteadOf(
  { cost, pool }: PayManaOptions,
  { byPermanent, reach }: PayBase,
  { spends, life, proposed, picked }: Paying,
): ReadonlyMap<ObjectId, ManaOption[]> {
  const found = new Map<ObjectId, ManaOption[]>()
  if (!proposed) return found
  const used = new Set(tapped(spends))
  for (const [id, abilities] of byPermanent) {
    if (used.has(id)) continue
    const kinds = new Map(abilities.map((option) => [optionKey(option), option]))
    const fit = [...kinds.values()].filter(
      (option) => takenInstead(cost, pool, spends, picked, option, life, reach) !== undefined,
    )
    if (fit.length > 0) found.set(id, fit)
  }
  return found
}

/** The permanents a press adds to the payment. */
export function payableOf(
  { cost, pool }: PayManaOptions,
  { byPermanent, reach }: PayBase,
  { spends, life }: Paying,
  instead: ReadonlyMap<ObjectId, ManaOption[]>,
): ObjectId[] {
  return [...byPermanent].flatMap(([id, abilities]) =>
    instead.has(id) || fittingOptions(cost, pool, spends, abilities, life, reach).length > 0 ? [id] : [],
  )
}

/** The permanents `spends` taps. */
export function tapped(spends: readonly Spend[]): ObjectId[] {
  return spends.flatMap((spend) => (spend.kind === 'tap' ? [spend.option.source.object] : []))
}

/** The sources whose mana ability does more than add mana (a roll, a discard), which a press activates at once. */
export function activatableOf(options: PayManaOptions, { byPermanent }: PayBase): ObjectId[] {
  return [...new Set((options.announced ?? []).map((ref) => ref.object))].filter((id) => !byPermanent.has(id))
}

/** What a payment opens with. */
export interface PayOpening extends PayBase {
  /** The game's payment, or undefined where it found none. */
  whole: Whole | undefined
  paying: Paying
  instead: ReadonlyMap<ObjectId, ManaOption[]>
  legal: readonly ObjectId[]
  activatable: readonly ObjectId[]
}

const counted = new WeakMap<PayManaOptions, PayManaOptions>()

/**
 * `options` with each source as this payment counts it (`ManaOption::r120_for`): mana a trigger adds to the tap
 * (Overflowing Mana, Snowfall) is the tap's own where it may be spent here, and left out where it may not.
 */
export function countedOptions(options: PayManaOptions): PayManaOptions {
  if (options.sources.every(({ r120_restricted }) => r120_restricted === undefined)) return options
  const known = counted.get(options)
  if (known !== undefined) return known
  const sources = options.sources.map(({ r120_restricted, ...option }): ManaOption => {
    const more = (r120_restricted ?? [])
      .filter(({ only }) => spendAllows(options.spend, only))
      .flatMap(({ mana }) => mana)
    return more.length === 0 ? option : { ...option, also: [...(option.also ?? []), ...more] }
  })
  const result = { ...options, sources }
  counted.set(options, result)
  return result
}

// Worked out once for a decision: its marks ask first, then its prompt.
const openings = new WeakMap<PayManaOptions, PayOpening>()

/** What the payment of `options` opens with: the game's payment laid out where there is one. */
export function payOpening(given: PayManaOptions): PayOpening {
  const options = countedOptions(given)
  const known = openings.get(options)
  if (known !== undefined) return known
  dearerByLife(options.cost, options.spend?.clphyr_more)
  const base = baseOf(options)
  const { proposal, cost, pool, sources } = options
  const whole = proposal === undefined ? undefined : fromPayment(proposal, cost, pool, sources)
  const spends = whole?.spends ?? []
  const paying = { spends, life: whole?.life ?? [], proposed: spends.length > 0, picked: NONE_PICKED }
  const instead = insteadOf(options, base, paying)
  const opening = {
    ...base,
    whole,
    paying,
    instead,
    legal: payableOf(options, base, paying, instead),
    activatable: activatableOf(options, base),
  }
  openings.set(options, opening)
  return opening
}
