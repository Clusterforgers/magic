/** What a payment leaves of the cards and abilities its player holds (`AskingView.at_stake`), in words; docs/web.md, Prompts by kind. */
import type { AtStake, ManaCost, ManaOption, ManaPool, ManaType, ObjectId } from '@/protocol/generated'
import { shapeOf, symbolText } from '../manaSymbols'
import { completable, madeBy } from './payment'
import type { Spend } from './payment'
import { andList } from './payText'

const NO_POOL: ManaPool = { counts: [0, 0, 0, 0, 0, 0] }

/** The sources `spends` leave untapped. */
function leftOf(sources: readonly ManaOption[], spends: readonly Spend[]): ManaOption[] {
  const used = new Set(spends.flatMap((spend) => (spend.kind === 'tap' ? [spend.option.source.object] : [])))
  return sources.filter((option) => !used.has(option.source.object))
}

/** What `left` lacks for `cost`: "no {U}", "too little {U}" where it makes some, "too little mana" where no colour is short. */
function shortOf(cost: ManaCost, left: readonly ManaOption[]): string {
  const asked = new Map<string, { mana: ManaType; count: number }>()
  for (const symbol of cost) {
    const shape = shapeOf(symbol)
    if (shape.kind !== 'colored' && shape.kind !== 'colorless') continue
    const mana = shape.kind === 'colored' ? shape.color : 'Colorless'
    const text = symbolText(symbol)
    asked.set(text, { mana, count: (asked.get(text)?.count ?? 0) + 1 })
  }
  for (const [text, { mana, count }] of asked) {
    const most = new Map<ObjectId, number>()
    for (const option of left) {
      const made = madeBy(option).filter((one) => one === mana).length
      most.set(option.source.object, Math.max(most.get(option.source.object) ?? 0, made))
    }
    const made = [...most.values()].reduce((sum, one) => sum + one, 0)
    if (made < count) return `${made === 0 ? 'no' : 'too little'} {${text}}`
  }
  return 'too little mana'
}

/** One thing at stake and whether the payment leaves it in reach; `short` is what it lacks then. */
export interface Judged {
  stake: AtStake
  kept: boolean
  short?: string
}

/** What `spends` leave of `stakes`, in their order. */
export function judged(
  stakes: readonly AtStake[],
  sources: readonly ManaOption[],
  spends: readonly Spend[],
): Judged[] {
  const left = leftOf(sources, spends)
  const reach = { sources: left, maxLife: 0 }
  return stakes.map((stake) => {
    const kept = stake.costs.some((cost) => completable(cost, NO_POOL, [], [], reach))
    const [first] = stake.costs
    return { stake, kept, ...(kept || first === undefined ? {} : { short: shortOf(first, left) }) }
  })
}

/** "for Counterspell", "for Counterspell and to use Mother of Runes", "for Counterspell and 2 more". */
function forWhat(stakes: readonly AtStake[], nameOf: (id: ObjectId) => string): string {
  const words = stakes.map((one) => `${one.ability === true ? 'to use' : 'for'} ${nameOf(one.object)}`)
  const all = [...new Set(words)]
  return all.length <= 2 ? andList(all) : `${all[0]} and ${all.length - 1} more`
}

/**
 * What is at stake in the payment as it stands: first what it puts out of reach ("Leaves no {U} for Counterspell."), or
 * else what it keeps ("Keeps mana for Counterspell."); empty where nothing is.
 */
export function stakeWords(all: readonly Judged[], nameOf: (id: ObjectId) => string): string {
  const lost = all.filter((one) => !one.kept)
  if (lost.length === 0) {
    return all.length === 0
      ? ''
      : `Keeps mana ${forWhat(
          all.map((one) => one.stake),
          nameOf,
        )}.`
  }
  const shorts = [...new Set(lost.map((one) => one.short))]
  return shorts
    .map((short) => {
      const those = lost.filter((one) => one.short === short).map((one) => one.stake)
      return `Leaves ${short ?? 'too little mana'} ${forWhat(those, nameOf)}.`
    })
    .join(' ')
}
