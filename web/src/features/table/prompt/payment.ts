/**
 * The arithmetic of paying a mana cost by hand, the way the engine checks it. A cost with hybrid or Phyrexian
 * symbols is first resolved (CR 601.2b): each such symbol is paid in one of its ways, which leaves some mana of
 * given kinds, some generic mana and some life. The payment is one the engine accepts when some resolution takes
 * exactly the life paid and exactly the mana chosen: every unit of a kind met, the rest generic, nothing left over.
 * A plain cost has one resolution, which is the cost itself.
 */
import type {
  Color,
  ManaCost,
  ManaOption,
  ManaPool,
  ManaSymbol,
  ManaType,
  ObjectId,
  Payment,
  Restricted,
  Spend as PaySpend,
} from '@/protocol/generated'
import { canPayLife, costValue, isPlain, LIFE_PER_SYMBOL, symbolText, waysOf } from '../manaSymbols'
import { spendAllows } from './spendRules'

/** The kinds of mana in the order of `ManaPool.counts`. */
export const MANA_TYPES: readonly ManaType[] = ['White', 'Blue', 'Black', 'Red', 'Green', 'Colorless']

/** One piece of the running payment: floating mana, restricted mana of the pool (`index` in `ManaPool.restricted`), or a permanent's mana ability. */
export type Spend =
  | { kind: 'pool'; mana: ManaType }
  | { kind: 'restricted'; index: number; restricted: Restricted }
  | { kind: 'tap'; option: ManaOption }
  | { kind: 'convoke'; creature: ObjectId; pays: Color | null }
  | { kind: 'improvise'; artifact: ObjectId }
  | { kind: 'delve'; card: ObjectId }

/** What a piece of the payment uses up, so it joins the payment once: a permanent, a card of the graveyard or one restricted mana of the pool. */
export function usedBy(spend: Spend): string | undefined {
  switch (spend.kind) {
    case 'tap':
      return `o:${spend.option.source.object}`
    case 'convoke':
      return `o:${spend.creature}`
    case 'improvise':
      return `o:${spend.artifact}`
    case 'delve':
      return `d:${spend.card}`
    case 'restricted':
      return `r:${spend.index}`
    case 'pool':
      return undefined
  }
}

/** The most times a payment uses one ability (`mana_repeat::MOST`). */
const MOST_USES = 8

/** True when using `option` neither taps, sacrifices nor exiles its source. */
const stays = (option: ManaOption): boolean =>
  option.tapless === true && option.sacrifice !== true && option.exile !== true

/**
 * True when the payment `spends` can use `option` once more: a source joins it once, and one that neither taps nor
 * sacrifices itself (`ManaOption.repeat`: Cadaverous Bloom, Skirk Prospector) as often as others are left for it to take.
 */
export function usableAgain(spends: readonly Spend[], option: ManaOption): boolean {
  const itself = `o:${option.source.object}`
  if (spends.some((spend) => spend.kind !== 'tap' && usedBy(spend) === itself)) return false
  const taps = spends.flatMap((spend) => (spend.kind === 'tap' ? [spend.option] : []))
  const uses = taps.filter((tap) => tap.source.object === option.source.object)
  // An ability that leaves its permanent as it is joins the tap of that permanent (`mana_repeat::apart`: Calciform Pools).
  const apart = !uses.some((tap) => tap.sacrifice === true || tap.exile === true)
  const before = apart ? uses.filter((tap) => stays(tap) === stays(option)) : uses
  if (before.length === 0) return option.sacrifice !== true || uses.length === 0
  if (option.repeat !== true || before.some((tap) => tap.repeat !== true)) return false
  if (before.length >= MOST_USES) return false
  return (option.takes ?? []).every((take) => {
    const shared = taps
      .flatMap((tap) => tap.takes ?? [])
      .filter((other) => other.from.some((id) => take.from.includes(id)))
    const open = new Set([take, ...shared].flatMap((other) => other.from))
    return shared.reduce((sum, other) => sum + other.count, take.count) <= open.size
  })
}

/** Where the generic-only payments (improvise, delve, a creature convoked for {1}) count in a tally of mana. */
const GENERIC = MANA_TYPES.length

/** How much generic mana a piece of the payment pays and nothing else: one for improvise, delve and convoke for {1}. */
export function genericOf(spend: Spend): number {
  return spend.kind === 'improvise' ||
    spend.kind === 'delve' ||
    (spend.kind === 'convoke' && spend.pays === null)
    ? 1
    : 0
}

/** The symbols of a cost (by place in it) that the payment pays with life instead of mana. */
export type LifeSymbols = readonly number[]

/** Mana by kind, in `MANA_TYPES` order. */
type Counts = number[]

const kindAt = (mana: ManaType): number => MANA_TYPES.indexOf(mana)

/** The mana one use of a source adds: `count` of what it produces (Sol Ring adds 2), then what `also` adds. */
export function madeBy(option: ManaOption): ManaType[] {
  return [...Array.from({ length: option.count ?? 1 }, () => option.produces), ...(option.also ?? [])]
}

/** The mana a piece of the payment makes. */
export function madeOf(spend: Spend): ManaType[] {
  switch (spend.kind) {
    case 'pool':
      return [spend.mana]
    case 'restricted':
      return [spend.restricted.mana]
    case 'tap':
      return madeBy(spend.option)
    case 'convoke':
      return spend.pays === null ? [] : [spend.pays]
    default:
      return []
  }
}

/** True when using the source costs mana (a Signet's `{1}`, a filter land's `{W/U}`), paid from mana made before it. */
export function costsMana(option: ManaOption): boolean {
  return (option.cost?.length ?? 0) > 0
}

/** How many of each kind of mana the payment makes, in `MANA_TYPES` order, before any source's own cost is paid. */
export function tally(spends: readonly Spend[]): Counts {
  const counts = [...MANA_TYPES.map(() => 0), 0]
  for (const mana of spends.flatMap(madeOf)) counts[kindAt(mana)] = (counts[kindAt(mana)] ?? 0) + 1
  counts[GENERIC] = spends.reduce((sum, spend) => sum + genericOf(spend), 0)
  return counts
}

/** The cost's mana value (CR 202.3): `{2/W}` is 2, every other symbol its own value. */
export function manaValue(cost: ManaCost): number {
  return costValue(cost)
}

/** One unit the cost asks for once its choices are made: mana of a kind, or any mana (`null`), from the symbol at `origin`. */
export interface Unit {
  need: ManaType | null
  origin: number
}

/** Every way to split `total` copies of a symbol among `ways`, the first way taking the most first. */
function splits(total: number, ways: number): number[][] {
  if (ways <= 1) return [[total]]
  const found: number[][] = []
  for (let take = total; take >= 0; take -= 1) {
    for (const rest of splits(total - take, ways - 1)) found.push([take, ...rest])
  }
  return found
}

/** The most answers each of the caches below holds before it starts again. */
const CACHE_SIZE = 20_000

/** `make()` for `key`, kept in `cache`: a payment search asks the same question many times. */
function cached<T>(cache: Map<string, T>, key: string, make: () => T): T {
  const had = cache.get(key)
  if (had !== undefined) return had
  if (cache.size >= CACHE_SIZE) cache.clear()
  const made = make()
  cache.set(key, made)
  return made
}

const DEARER = new WeakMap<ManaCost, readonly number[]>()

/**
 * Says that `cost` takes `more` generic mana by the number of its symbols life pays (`Spend.clphyr_more`): a limit on the
 * total ("costs three mana to cast") counts the mana left.
 */
export function dearerByLife(cost: ManaCost, more: readonly number[] | undefined): void {
  if (more !== undefined && more.length > 0) DEARER.set(cost, more)
}

/** The generic mana `cost` takes more while life pays the symbols `life` names. */
export function moreByLife(cost: ManaCost, life: LifeSymbols): number {
  const more = DEARER.get(cost)
  return more === undefined ? 0 : (more[life.length] ?? more.at(-1) ?? 0)
}

const RESOLUTIONS = new Map<string, Unit[][]>()

/**
 * Every way to make the cost's choices when `life` names the symbols that life pays: the units each leaves to pay
 * with mana. Equal symbols sit side by side in a cost, so their copies are split among the ways, not permuted.
 */
export function resolutions(cost: ManaCost, life: LifeSymbols = []): Unit[][] {
  const more = moreByLife(cost, life)
  return cached(RESOLUTIONS, `${JSON.stringify(cost)}|${life.join()}|${more}`, () =>
    resolutionsOf(cost, life).map((units) => [
      ...units,
      ...Array.from({ length: more }, (): Unit => ({ need: null, origin: cost.length })),
    ]),
  )
}

/** [`resolutions`] worked out. */
function resolutionsOf(cost: ManaCost, life: LifeSymbols): Unit[][] {
  const paid = new Set(life)
  const groups: { symbol: ManaSymbol; origins: number[] }[] = []
  cost.forEach((symbol, index) => {
    if (paid.has(index)) return
    const last = groups.at(-1)
    if (last !== undefined && symbolText(last.symbol) === symbolText(symbol)) last.origins.push(index)
    else groups.push({ symbol, origins: [index] })
  })
  let found: Unit[][] = [[]]
  for (const { symbol, origins } of groups) {
    const ways = waysOf(symbol).filter((way) => way.kind !== 'life')
    const options = splits(origins.length, ways.length)
    found = found.flatMap((units) =>
      options.map((split) => {
        const next = [...units]
        let copy = 0
        ways.forEach((way, at) => {
          for (let n = 0; n < (split[at] ?? 0); n += 1) {
            const origin = origins[copy]
            copy += 1
            if (origin === undefined) continue
            if (way.kind === 'mana') next.push({ need: way.mana, origin })
            if (way.kind === 'generic') {
              for (let g = 0; g < way.count; g += 1) next.push({ need: null, origin })
            }
          }
        })
        return next
      }),
    )
  }
  return found
}

/** What a plain cost asks once its choices are made: mana of each kind and more mana of any kind. */
interface Ask {
  typed: Counts
  any: number
}

/** Every way to pay the mana of `cost` (life never pays a source's own cost). */
function asksOf(cost: ManaCost): Ask[] {
  return resolutions(cost).map((units) => {
    const typed = MANA_TYPES.map(() => 0)
    for (const unit of units) {
      if (unit.need !== null) typed[kindAt(unit.need)] = (typed[kindAt(unit.need)] ?? 0) + 1
    }
    return { typed, any: units.filter((unit) => unit.need === null).length }
  })
}

/** Every way to take `ask` out of `free`: its kinds first, then its generic part from any kinds. */
function takeWays(free: Counts, ask: Ask): Counts[] {
  const left = free.map((have, at) => have - (ask.typed[at] ?? 0))
  if (left.some((have) => have < 0)) return []
  const found: Counts[] = []
  const walk = (at: number, need: number, now: Counts): void => {
    if (need === 0) {
      found.push(now)
      return
    }
    // The generic-only payments stay where they are: a source's own cost is paid from mana, not from them.
    if (at >= GENERIC) return
    for (let take = Math.min(need, now[at] ?? 0); take >= 0; take -= 1) {
      walk(
        at + 1,
        need - take,
        now.map((have, kind) => (kind === at ? have - take : have)),
      )
    }
  }
  walk(0, ask.any, left)
  return found
}

const sourceKey = (option: ManaOption): string => `${option.source.object}:${option.source.ability}`

/**
 * The mana the payment leaves for the cost, once for every way to pay the sources that cost mana from mana made
 * before them (CR 605.3b), as the engine reads a payment (`mana_cost.rs`): floating mana and the other sources come
 * first, the ones that cost mana in any order. Empty when no order pays them all.
 */
export function netMana(spends: readonly Spend[]): Counts[] {
  const plain = spends.filter((spend) => spend.kind !== 'tap' || !costsMana(spend.option))
  const costly = spends.flatMap((spend) =>
    spend.kind === 'tap' && costsMana(spend.option)
      ? [`${madeBy(spend.option).join()}/${JSON.stringify(spend.option.cost)}`]
      : [],
  )
  return cached(NET_MANA, `${tally(plain).join()}|${costly.sort().join(';')}`, () => netManaOf(spends))
}

const NET_MANA = new Map<string, Counts[]>()

/** [`netMana`] worked out. */
function netManaOf(spends: readonly Spend[]): Counts[] {
  const costly = spends.flatMap((spend) =>
    spend.kind === 'tap' && costsMana(spend.option) ? [spend.option] : [],
  )
  const plain = spends.filter((spend) => spend.kind !== 'tap' || !costsMana(spend.option))
  const seen = new Set<string>()
  const found = new Map<string, Counts>()
  const walk = (now: Counts, rest: readonly ManaOption[]): void => {
    const key = `${now.join()}|${rest.map(sourceKey).join()}`
    if (seen.has(key)) return
    seen.add(key)
    if (rest.length === 0) {
      found.set(now.join(), now)
      return
    }
    rest.forEach((option, at) => {
      const others = rest.filter((_, other) => other !== at)
      for (const ask of asksOf(option.cost ?? [])) {
        for (const after of takeWays(now, ask)) {
          const next = [...after]
          for (const mana of madeBy(option)) next[kindAt(mana)] = (next[kindAt(mana)] ?? 0) + 1
          walk(next, others)
        }
      }
    })
  }
  walk(tally(plain), costly)
  return [...found.values()]
}

/** True when the mana `spends` make, after their own costs, can pay the mana cost of using `option` now. */
export function canFund(spends: readonly Spend[], option: ManaOption): boolean {
  if (!costsMana(option)) return true
  const asks = asksOf(option.cost ?? [])
  return netMana(spends).some((free) => asks.some((ask) => takeWays(free, ask).length > 0))
}

/** What the units still ask for after the payment: the kinds not met, the generic part not met, and mana with no place. */
interface Placement {
  owed: Unit[]
  genericOwed: number
  waste: number
}

/** Puts the payment's mana against the units: each kind meets its own, and what is left over goes to generic. */
function place(cost: ManaCost, units: readonly Unit[], have: Counts): Placement {
  const owed: Unit[] = []
  let leftover = have[GENERIC] ?? 0
  // A plain symbol meets mana first, so a hybrid one stays open as long as it can.
  const plainFirst = (unit: Unit): number => {
    const symbol = cost[unit.origin]
    return symbol !== undefined && isPlain(symbol) ? 0 : 1
  }
  MANA_TYPES.forEach((type, index) => {
    const typed = units
      .filter((unit) => unit.need === type)
      .sort((a, b) => plainFirst(a) - plainFirst(b) || a.origin - b.origin)
    const got = have[index] ?? 0
    owed.push(...typed.slice(got))
    leftover += Math.max(0, got - typed.length)
  })
  const generic = units.filter((unit) => unit.need === null).length
  return { owed, genericOwed: Math.max(0, generic - leftover), waste: Math.max(0, leftover - generic) }
}

/** A resolution the payment so far fits into, with what it leaves owed. */
interface Candidate {
  units: Unit[]
  placement: Placement
}

/**
 * The resolutions, for each way the payment funds its sources, in which no mana of the payment goes to waste. A piece
 * that makes several mana (Sol Ring, a Gilded Lotus) may make more than the cost takes: the surplus floats (CR 106.4)
 * as long as no piece is spare, so that no piece could be left out with the rest still paying (`mana_plan::rest_after`).
 */
function candidates(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols): Candidate[] {
  const all = placements(cost, spends, life)
  const tight = all.filter((candidate) => candidate.placement.waste === 0)
  if (tight.length === all.length || !spends.some((spend) => madeOf(spend).length > 1)) return tight
  return spare(cost, spends, life) ? tight : all
}

/** Every resolution against every way the payment funds its sources, mana with no place included. */
function placements(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols): Candidate[] {
  const ways = resolutions(cost, life)
  return netMana(spends).flatMap((have) =>
    ways.map((units) => ({ units, placement: place(cost, units, have) })),
  )
}

/** True when some piece of the payment could be left out and the rest would still pay the cost, surplus floating. */
function spare(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols): boolean {
  return spends.some((_, at) =>
    placements(
      cost,
      spends.filter((__, other) => other !== at),
      life,
    ).some(({ placement }) => placement.owed.length === 0 && placement.genericOwed === 0),
  )
}

const owedValue = ({ placement }: Candidate): number => placement.owed.length + placement.genericOwed

/** The resolution that leaves the least owed. */
function closest(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols): Candidate | undefined {
  let best: Candidate | undefined
  for (const candidate of candidates(cost, spends, life)) {
    if (best === undefined || owedValue(candidate) < owedValue(best)) best = candidate
  }
  return best
}

/**
 * What is still owed after `spends`: the symbols not yet met, as the cost wrote them (a hybrid symbol stays hybrid
 * until mana of one of its colours meets it), and the generic mana still missing.
 */
export function owed(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols = []): ManaCost {
  const best = closest(cost, spends, life)
  if (best === undefined) return cost.filter((_, index) => !life.includes(index))
  const symbols = [...best.placement.owed]
    .sort((a, b) => a.origin - b.origin)
    .flatMap((unit) => {
      const symbol = cost[unit.origin]
      return symbol === undefined ? [] : [symbol]
    })
  return best.placement.genericOwed > 0 ? [{ Generic: best.placement.genericOwed }, ...symbols] : symbols
}

/** True when `spends` and `life` are a payment the engine accepts: nothing owed, nothing over, exactly the life paid. */
export function covers(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols = []): boolean {
  if (!exact(cost, spends, life)) return false
  // With a source that costs mana or makes several the engine also refuses a part that could be left out (`spent_of`).
  if (
    !spends.some((spend) => (spend.kind === 'tap' && costsMana(spend.option)) || madeOf(spend).length > 1)
  ) {
    return true
  }
  return !spare(cost, spends, life)
}

/** Mana a payment makes and does not use: how much, and its kind where it can only be one. */
export interface LeftOver {
  count: number
  kind: ManaType | null
}

/** What stays in the pool once a payment that covers the cost is made (CR 106.4); null where nothing does. */
export function leftOver(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols = []): LeftOver | null {
  const readings = netMana(spends).flatMap((have) =>
    resolutions(cost, life).flatMap((units) => {
      const { owed, genericOwed, waste } = place(cost, units, have)
      return owed.length > 0 || genericOwed > 0 ? [] : [{ have, units, waste }]
    }),
  )
  const count = Math.min(...readings.map(({ waste }) => waste))
  if (readings.length === 0 || count === 0) return null
  const kinds = new Set(
    readings.flatMap(({ have, units }) =>
      MANA_TYPES.filter((type, at) => (have[at] ?? 0) > units.filter((unit) => unit.need === type).length),
    ),
  )
  const [kind = null] = kinds
  return { count, kind: kinds.size === 1 ? kind : null }
}

/** True when some way of reading the payment meets the cost with nothing owed and nothing over. */
function exact(cost: ManaCost, spends: readonly Spend[], life: LifeSymbols): boolean {
  return candidates(cost, spends, life).some(
    (candidate) => candidate.placement.owed.length === 0 && candidate.placement.genericOwed === 0,
  )
}

/** The most sources that cost mana a search adds to a payment. */
const CHAIN = 4

/** The most payments `completable` looks at, after the greedy payment, before it gives the benefit of the doubt. */
const SEARCH_BUDGET = 60

/** The most payments `completion` looks at in its order before it takes the greedy payment instead. */
const COMPLETION_BUDGET = 400

/** The most payments `fromPayment` reads through. */
const READ_BUDGET = 4_000

/** True when the source may be used by hand: its mana has no restriction, or the restriction allows `spend`. */
export function usableByHand(option: ManaOption, spend?: PaySpend): boolean {
  return spendAllows(spend, option.only)
}

/** What is left to finish a payment with: every source of the decision and the most life it may take. */
export interface Reach {
  sources: readonly ManaOption[]
  maxLife: number
  /** What the payment is for, which decides what restricted mana may pay it. */
  spend?: PaySpend
  /** Every other piece that may join: the restricted mana of the pool that may pay it, creatures to convoke, artifacts to improvise, cards to delve. */
  extras?: readonly Spend[]
  /** The most artifacts and creatures that may be tapped to improvise: a waterbend cost takes them for its own part only. */
  improviseMost?: number
}

/** How many more pieces of `spends` may improvise. */
function improvisesLeft(spends: readonly Spend[], reach: Reach): number {
  if (reach.improviseMost === undefined) return Number.POSITIVE_INFINITY
  return reach.improviseMost - spends.filter((spend) => spend.kind === 'improvise').length
}

/** `life` and every larger set of Phyrexian symbols paid with life within `maxLife`, the smallest first. */
function lifeSupersets(cost: ManaCost, life: LifeSymbols, maxLife: number): LifeSymbols[] {
  const open = cost.flatMap((symbol, index) => (canPayLife(symbol) && !life.includes(index) ? [index] : []))
  let found: LifeSymbols[] = [life]
  for (const index of open) found = [...found, ...found.map((set) => [...set, index])]
  return found
    .filter((set) => lifeOf(set) <= Math.max(maxLife, lifeOf(life)))
    .sort((a, b) => a.length - b.length)
}

/**
 * True when more of the floating mana, the sources of `reach` not used yet and life for more Phyrexian symbols (within
 * `maxLife`) can finish the payment so the engine accepts it. Each permanent is used as `usableAgain` says; additions are tried in one
 * order (a set, not a sequence), and a payment with waste goes on only while a source that costs mana could still
 * take the extra mana. Permanents with the same options are one choice, a payment stops growing once it has more
 * pieces than mana to use, and the answers are kept for the decision (`reach`), so a crowded board stays quick.
 */
export function completable(
  cost: ManaCost,
  pool: ManaPool,
  spends: readonly Spend[],
  life: LifeSymbols,
  reach: Reach,
): boolean {
  if (improvisesLeft(spends, reach) < 0) return false
  const known = knowledgeOf(reach)
  const key = `${JSON.stringify(cost)}#${JSON.stringify(pool)}#${life.join()}#${spends
    .map((spend) => pieceKey(spend, known))
    .sort()
    .join(';')}`
  const cached = known.completable.get(key)
  if (cached !== undefined) return cached
  const found =
    greedy(cost, pool, spends, life, reach, known) !== undefined ||
    search(cost, pool, spends, life, reach, () => false, SEARCH_BUDGET) !== undefined
  known.completable.set(key, found)
  return found
}

/**
 * The payment made by adding, one at a time, the piece that leaves the least owed (the floating mana and one source
 * of each kind weighed at each step, the ones `prefer` names first among equals), when it finishes; `undefined` when
 * it stops short. Most payments that can be finished are finished this way at once; otherwise `search` decides.
 */
function greedy(
  cost: ManaCost,
  pool: ManaPool,
  spends: readonly Spend[],
  life: LifeSymbols,
  reach: Reach,
  known: Knowledge,
  prefer: (option: ManaOption) => boolean = () => false,
): Spend[] | undefined {
  const options = reach.sources
    .filter((option) => usableByHand(option, reach.spend))
    .sort((a, b) => Number(prefer(b)) - Number(prefer(a)))
  let now = [...spends]
  for (;;) {
    if (covers(cost, now, life)) return now
    const here = closest(cost, now, life)
    if (here === undefined) return undefined
    const pieces: Spend[] = MANA_TYPES.flatMap((mana): Spend[] =>
      poolLeft(pool, now, mana) > 0 ? [{ kind: 'pool', mana }] : [],
    )
    const kinds = new Set<string>()
    for (const option of options) {
      const kind = `${kindOf(option, known)}${prefer(option) ? '+' : ''}`
      if (!usableAgain(now, option) || kinds.has(kind)) continue
      kinds.add(kind)
      if (canFund(now, option)) pieces.push({ kind: 'tap', option })
    }
    let best: { next: Spend[]; owes: number } | undefined
    for (const piece of pieces) {
      const next = [...now, piece]
      const after = closest(cost, next, life)
      if (after === undefined) continue
      const owes = owedValue(after)
      if (best === undefined || owes < best.owes) best = { next, owes }
    }
    if (best === undefined || best.owes >= owedValue(here)) return undefined
    now = best.next
  }
}

/** What the searches of one decision share: each permanent's kind and the answers `completable` gave. */
interface Knowledge {
  /** The kind of each permanent of the sources: every option it has, without its object. */
  kinds: Map<ObjectId, string>
  completable: Map<string, boolean>
}

const KNOWLEDGE = new WeakMap<Reach, Knowledge>()

/** The kinds of the permanents of `reach`, worked out once per decision. */
function knowledgeOf(reach: Reach): Knowledge {
  const had = KNOWLEDGE.get(reach)
  if (had !== undefined) return had
  const parts = new Map<ObjectId, string[]>()
  for (const option of reach.sources) {
    const { source, ...rest } = option
    const list = parts.get(source.object) ?? []
    list.push(`${source.ability}:${JSON.stringify(rest)}`)
    parts.set(source.object, list)
  }
  const known: Knowledge = {
    kinds: new Map([...parts].map(([object, list]) => [object, list.join('|')])),
    completable: new Map(),
  }
  KNOWLEDGE.set(reach, known)
  return known
}

/**
 * What a source stands for in a search: permanents with the same options are alike, so a payment with one of them
 * finishes exactly when it does with the other.
 */
function kindOf(option: ManaOption, known: Knowledge): string {
  return `${known.kinds.get(option.source.object) ?? `#${option.source.object}`}>${option.source.ability}`
}

/** A piece of the payment as `completable` remembers it: a tap by the kind of its permanent, the rest by what it uses. */
function pieceKey(spend: Spend, known: Knowledge): string {
  if (spend.kind === 'tap') return `t:${kindOf(spend.option, known)}`
  if (spend.kind === 'pool') return `p:${spend.mana}`
  if (spend.kind === 'convoke') return `c:${spend.creature}:${spend.pays ?? ''}`
  return usedBy(spend) ?? spend.kind
}

/** The most mana a source's own cost takes ({W/U} takes one, {2} two). */
function costTakes(option: ManaOption): number {
  if (!costsMana(option)) return 0
  const had = TAKES.get(option)
  if (had !== undefined) return had
  const takes = Math.max(
    0,
    ...asksOf(option.cost ?? []).map((ask) => ask.typed.reduce((a, b) => a + b, 0) + ask.any),
  )
  TAKES.set(option, takes)
  return takes
}

const TAKES = new WeakMap<ManaOption, number>()

/** The most units a resolution of the cost leaves to pay with mana when `life` pays its symbols. */
function mostUnits(cost: ManaCost, life: LifeSymbols): number {
  return Math.max(0, ...resolutions(cost, life).map((units) => units.length))
}

/** A whole payment: its pieces and the Phyrexian symbols life pays. */
export interface Whole {
  spends: readonly Spend[]
  life: LifeSymbols
}

/**
 * A payment that finishes `spends` and `life` as `completable` finds it, the pieces added after the ones chosen; the
 * sources `prefer` names are tried first (the game's own payment). `undefined` when none is found within the search.
 */
export function completion(
  cost: ManaCost,
  pool: ManaPool,
  spends: readonly Spend[],
  life: LifeSymbols,
  reach: Reach,
  prefer: (option: ManaOption) => boolean = () => false,
): Whole | undefined {
  const found = search(cost, pool, spends, life, reach, prefer, COMPLETION_BUDGET)
  // On a crowded board the search in order may give up: the greedy payment finishes it instead.
  if (found !== 'budget') return found
  const quick = greedy(cost, pool, spends, life, reach, knowledgeOf(reach), prefer)
  return quick === undefined ? undefined : { spends: quick, life }
}

/** The search of `completable` and `completion`: a payment found, none, or `budget` when it gave up looking. */
function search(
  cost: ManaCost,
  pool: ManaPool,
  spends: readonly Spend[],
  life: LifeSymbols,
  reach: Reach,
  prefer: (option: ManaOption) => boolean,
  nodes: number,
): Whole | 'budget' | undefined {
  // The sources that cost mana come last, so the ones that fund them are tried before them.
  const options = reach.sources
    .filter((option) => usableByHand(option, reach.spend))
    .sort((a, b) => Number(costsMana(a)) - Number(costsMana(b)) || Number(prefer(b)) - Number(prefer(a)))
  const extras = reach.extras ?? []
  const known = knowledgeOf(reach)
  // How far a source that costs mana can lower the count of pieces against what they pay: one less than its cost.
  const drops = new Map<ObjectId, number>()
  for (const option of options) {
    const drop = costTakes(option) - 1
    if (drop > 0) drops.set(option.source.object, Math.max(drop, drops.get(option.source.object) ?? 0))
  }
  const allDrops = [...drops.values()].reduce((sum, drop) => sum + drop, 0)
  let budget = nodes
  let found: Whole | 'budget' | undefined
  let most = 0
  const walk = (paid: LifeSymbols, now: readonly Spend[], from: number, mana: number, next = 0): boolean => {
    budget -= 1
    if (budget < 0) {
      found = 'budget'
      return true
    }
    const taken = new Set(now.flatMap((spend) => usedBy(spend) ?? []))
    // Each piece of an accepted payment puts at least one of its mana to use, on the cost or on a source's own cost
    // (else it could be left out), so more pieces than that use can never be finished, whatever joins them.
    const fed = now.reduce((sum, spend) => sum + (spend.kind === 'tap' ? costTakes(spend.option) : 0), 0)
    const usedDrops = [...drops].reduce(
      (sum, [object, drop]) => sum + (taken.has(`o:${object}`) ? drop : 0),
      0,
    )
    if (now.length - fed - (allDrops - usedDrops) > most) return false
    if (covers(cost, now, paid)) {
      found = { spends: now, life: paid }
      return true
    }
    const used = (option: ManaOption): boolean => !usableAgain(now, option)
    // As the game's own payment (`mana_cost::CHAIN`), a search adds sources that cost mana only up to a few in all.
    const chained = now.filter((spend) => spend.kind === 'tap' && costsMana(spend.option)).length < CHAIN
    const sinks = chained && options.some((option) => costsMana(option) && !used(option))
    if (!sinks && candidates(cost, now, paid).length === 0) return false
    for (let kind = mana; kind < MANA_TYPES.length; kind += 1) {
      const type = MANA_TYPES[kind]
      if (type !== undefined && poolLeft(pool, now, type) > 0) {
        if (walk(paid, [...now, { kind: 'pool', mana: type }], 0, kind)) return true
      }
    }
    // Of permanents alike only the first one left is tried: a payment the next one finishes, the first finishes too.
    const tried = new Set<string>()
    for (let at = from; at < options.length; at += 1) {
      const option = options[at]
      if (option === undefined || used(option) || (!chained && costsMana(option))) continue
      const kind = `${kindOf(option, known)}${prefer(option) ? '+' : ''}`
      if (tried.has(kind) || !canFund(now, option)) continue
      tried.add(kind)
      const from = option.repeat === true ? at : at + 1
      if (walk(paid, [...now, { kind: 'tap', option }], from, MANA_TYPES.length)) return true
    }
    // Cards that pay alike (delve, improvise) are tried as the first one left, so their order never multiplies the search.
    const alike = new Set<string>()
    for (let at = next; at < extras.length; at += 1) {
      const extra = extras[at]
      const key = extra === undefined ? undefined : usedBy(extra)
      if (extra === undefined || key === undefined || taken.has(key)) continue
      if (extra.kind === 'improvise' && improvisesLeft(now, reach) <= 0) continue
      const twin = extra.kind === 'delve' || extra.kind === 'improvise' ? extra.kind : undefined
      if (twin !== undefined) {
        if (alike.has(twin)) continue
        alike.add(twin)
      }
      if (
        walk(paid, [...now, extra], options.length, MANA_TYPES.length, twin === undefined ? at + 1 : next)
      ) {
        return true
      }
    }
    return false
  }
  for (const paid of lifeSupersets(cost, life, reach.maxLife)) {
    most = mostUnits(cost, paid)
    if (walk(paid, spends, 0, 0)) return found
  }
  return undefined
}

/**
 * The game's payment (`PayOptions.proposal`) as the pieces the prompt shows: the floating mana, the restricted mana
 * of `pool`, the sources tapped with the kind each makes, convoke, improvise, delve and the Phyrexian symbols life
 * pays, chosen so the whole covers `cost`. `undefined` when no reading of it does.
 */
export function fromPayment(
  payment: Payment,
  cost: ManaCost,
  pool: ManaPool,
  sources: readonly ManaOption[],
): Whole | undefined {
  const fixed: Spend[] = payment.pool.map((mana): Spend => ({ kind: 'pool', mana }))
  const held = pool.restricted ?? []
  const usedRestricted = new Set<number>()
  for (const restricted of payment.restricted ?? []) {
    const index = held.findIndex(
      (entry, at) => !usedRestricted.has(at) && JSON.stringify(entry) === JSON.stringify(restricted),
    )
    if (index < 0) return undefined
    usedRestricted.add(index)
    fixed.push({ kind: 'restricted', index, restricted })
  }
  for (const one of payment.convoke ?? [])
    fixed.push({ kind: 'convoke', creature: one.creature, pays: one.pays })
  for (const artifact of payment.improvise ?? []) fixed.push({ kind: 'improvise', artifact })
  for (const card of payment.delve ?? []) fixed.push({ kind: 'delve', card })
  // Each tap names an ability; which kind of mana it makes is read back from what the cost needs.
  const ways = payment.taps.map((tap) =>
    sources.filter((option) => option.source.object === tap.object && option.source.ability === tap.ability),
  )
  if (ways.some((options) => options.length === 0)) return undefined
  const symbols = cost.flatMap((symbol, index) => (canPayLife(symbol) ? [index] : []))
  const count = Math.round(payment.life / LIFE_PER_SYMBOL)
  const lives: LifeSymbols[] = []
  const choose = (from: number, picked: number[]): void => {
    if (picked.length === count) {
      lives.push(picked)
      return
    }
    for (let at = from; at < symbols.length; at += 1) choose(at + 1, [...picked, symbols[at] ?? 0])
  }
  choose(0, [])
  let budget = READ_BUDGET
  const pick = (at: number, now: Spend[], life: LifeSymbols): Whole | undefined => {
    budget -= 1
    if (budget < 0) return undefined
    const options = ways[at]
    if (options === undefined) return covers(cost, now, life) ? { spends: now, life } : undefined
    for (const option of options) {
      const found = pick(at + 1, [...now, { kind: 'tap', option }], life)
      if (found !== undefined) return found
    }
    return undefined
  }
  for (const life of lives) {
    const found = pick(0, fixed, life)
    if (found !== undefined) return found
  }
  return undefined
}

/**
 * True when one more `mana` would still go toward the cost. Mana beyond what the colours ask for goes to the generic
 * part, so it fits only while generic mana is owed; anything else is a payment the engine would refuse.
 */
export function fits(
  cost: ManaCost,
  spends: readonly Spend[],
  mana: ManaType,
  life: LifeSymbols = [],
): boolean {
  return candidates(cost, [...spends, { kind: 'pool', mana }], life).length > 0
}

/** The life the payment pays: 2 for each symbol life pays. */
export function lifeOf(life: LifeSymbols): number {
  return life.length * LIFE_PER_SYMBOL
}

/** The payment as the wire takes it: the floating mana to spend, the abilities to tap and the life to pay. */
export function toPayment(spends: readonly Spend[], life: LifeSymbols = []): Payment {
  const restricted = spends.flatMap((spend) => (spend.kind === 'restricted' ? [spend.restricted] : []))
  const convoke = spends.flatMap((spend) =>
    spend.kind === 'convoke' ? [{ creature: spend.creature, pays: spend.pays }] : [],
  )
  const improvise = spends.flatMap((spend) => (spend.kind === 'improvise' ? [spend.artifact] : []))
  const delve = spends.flatMap((spend) => (spend.kind === 'delve' ? [spend.card] : []))
  return {
    pool: spends.flatMap((spend) => (spend.kind === 'pool' ? [spend.mana] : [])),
    ...(restricted.length > 0 ? { restricted } : {}),
    ...(convoke.length > 0 ? { convoke } : {}),
    ...(improvise.length > 0 ? { improvise } : {}),
    ...(delve.length > 0 ? { delve } : {}),
    taps: spends.flatMap((spend) => (spend.kind === 'tap' ? [spend.option.source] : [])),
    life: lifeOf(life),
  }
}

/** How much of the pool `spends` has used, of one kind of mana. */
export function poolUsed(spends: readonly Spend[], mana: ManaType): number {
  return spends.filter((spend) => spend.kind === 'pool' && spend.mana === mana).length
}

/** How much of one kind of mana the pool still holds after `spends`. */
export function poolLeft(pool: ManaPool, spends: readonly Spend[], mana: ManaType): number {
  return (pool.counts[MANA_TYPES.indexOf(mana)] ?? 0) - poolUsed(spends, mana)
}

/**
 * True when `spend` may join the payment: floating mana is left for it, a permanent is tapped once (the engine would
 * tap it again for a second ability; `usableAgain` has the exception), a source that costs mana comes after the mana that pays for it, and nothing
 * is wasted. With `reach` (every source of the decision) "nothing is wasted" means the payment can still be
 * finished from what is left (`completable`); without it, that all the mana chosen has a place in the cost.
 */
export function allowed(
  cost: ManaCost,
  pool: ManaPool,
  spends: readonly Spend[],
  spend: Spend,
  life: LifeSymbols = [],
  reach?: Reach,
): boolean {
  if (spend.kind === 'pool' && poolLeft(pool, spends, spend.mana) <= 0) return false
  const key = usedBy(spend)
  const used =
    spend.kind === 'tap'
      ? !usableAgain(spends, spend.option)
      : key !== undefined && spends.some((other) => usedBy(other) === key)
  if (used) return false
  if (spend.kind === 'restricted' && !spendAllows(reach?.spend, spend.restricted.only)) return false
  if (spend.kind === 'tap') {
    if (!usableByHand(spend.option, reach?.spend)) return false
    if (!canFund(spends, spend.option)) return false
  }
  const next = [...spends, spend]
  if (reach === undefined) return candidates(cost, next, life).length > 0
  // A payment that covers the cost is finished: more joins it only while the whole still covers it.
  if (covers(cost, spends, life)) return covers(cost, next, life)
  return completable(cost, pool, next, life, reach)
}

/** What tells two abilities of one permanent apart for a payment: the mana they make and what they cost. */
export const optionKey = (option: ManaOption): string =>
  `${madeBy(option).join()}|${JSON.stringify(option.cost ?? [])}|${String(option.sacrifice ?? false)}`

/** The options of one permanent that may join the payment, one per kind of use (two abilities alike are one). */
export function fittingOptions(
  cost: ManaCost,
  pool: ManaPool,
  spends: readonly Spend[],
  abilities: readonly ManaOption[],
  life: LifeSymbols = [],
  reach?: Reach,
): ManaOption[] {
  const seen = new Set<string>()
  return abilities.filter((option) => {
    const key = optionKey(option)
    if (seen.has(key) || !allowed(cost, pool, spends, { kind: 'tap', option }, life, reach)) return false
    seen.add(key)
    return true
  })
}

/**
 * The payment after `spends` lose the one at `index`, and with it every source that costs mana and can no longer be
 * paid for by the mana chosen before it.
 */
export function withoutSpend(spends: readonly Spend[], index: number): Spend[] {
  const kept: Spend[] = []
  spends.forEach((spend, at) => {
    if (at === index) return
    if (spend.kind === 'tap' && !canFund(kept, spend.option)) return
    kept.push(spend)
  })
  return kept
}

/** A symbol life can pay: whether it does now, and whether that can be changed without breaking the payment. */
export interface LifeChoice {
  /** The symbol's place in the cost. */
  index: number
  paid: boolean
  /** True when the choice can be flipped: the life is there to pay (CR 119.4) and the mana chosen still fits. */
  available: boolean
}

/**
 * The Phyrexian symbols of the cost with what the player may do about each. At most `maxLife` may be paid in all
 * (the most the engine allows, within the life total), and a change that would leave mana with no place is refused.
 */
export function lifeChoices(
  cost: ManaCost,
  spends: readonly Spend[],
  life: LifeSymbols,
  maxLife: number,
): LifeChoice[] {
  return cost.flatMap((symbol, index) => {
    if (!canPayLife(symbol)) return []
    const paid = life.includes(index)
    const after = paid ? life.filter((other) => other !== index) : [...life, index]
    const room = paid || lifeOf(after) <= maxLife
    return [{ index, paid, available: room && candidates(cost, spends, after).length > 0 }]
  })
}
