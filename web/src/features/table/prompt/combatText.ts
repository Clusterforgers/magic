/** The combat prompts in plain words: who is attacked, how many attack where, who blocks what. */
import type { AttackerOption, AttackTarget, ManaCost, ObjectId, PlayerId } from '@/protocol/generated'
import { battleWords } from '../cardModel'
import { symbolText } from '../manaSymbols'
import { manaValue } from './payment'
import { andList, costWords } from './payText'

/** What `option` costs to attack `target` in mana (CR 508.1h): the tax the view names, else nothing. */
export function attackTaxOf(option: AttackerOption, target: AttackTarget): ManaCost {
  return option.tax?.find(([to]) => sameTarget(to, target))?.[1] ?? []
}

/** What `option` costs to attack `target` in life. */
export function attackLifeOf(option: AttackerOption, target: AttackTarget): number {
  return option.life?.find(([to]) => sameTarget(to, target))?.[1] ?? 0
}

/** The short words on a card: "Pay 2", "Pay 1W", "Pay 2 + 2 life". */
export function costLabel(cost: ManaCost, life: number, verb: 'Pay'): string {
  const parts = [
    ...(cost.length === 0 ? [] : [cost.map(symbolText).join('')]),
    ...(life > 0 ? [`${life} life`] : []),
  ]
  return `${verb} ${parts.join(' + ')}`
}

/** "costs 2 generic","costs 1 white and 2 life", or '' while attacking is free. */
export function costPhrase(cost: ManaCost, life: number): string {
  const parts = [...(cost.length === 0 ? [] : [costWords(cost)]), ...(life > 0 ? [`${life} life`] : [])]
  return parts.length === 0 ? '' : `costs ${andList(parts)}`
}

/**
 * The cost line of the attack screen: the total of the chosen attackers against the mana the player surely has, in
 * words. '' when nothing is taxed.
 */
export function costLine(
  declared: readonly { cost: ManaCost; life: number }[],
  taxed: boolean,
  mana: number | undefined,
): string {
  if (!taxed) return ''
  const available = mana === undefined ? '' : ` You have ${mana} mana available.`
  if (declared.length === 0)
    return `Some creatures cost mana to attack. Choose attackers to see the total.${available}`
  const total = declared.flatMap((entry) => entry.cost)
  const owed = costPhrase(
    total,
    declared.reduce((sum, entry) => sum + entry.life, 0),
  )
  if (owed === '') return 'These attackers cost nothing.'
  const over = mana !== undefined && manaValue(total) > mana ? ' That is more than you surely have.' : ''
  return `The attack ${owed}.${available}${over} You pay after you confirm.`
}

/** How a defender is called: a short name for cards and sums, a longer one where it must be told apart. */
export interface TargetNames {
  /** "Ana", or the planeswalker's name. */
  short(target: AttackTarget): string
  /** "Ana", or "Jace, Bo's planeswalker". */
  long(target: AttackTarget): string
}

/** A key that is equal for equal targets, for maps and `<option value>`. */
export function targetKey(target: AttackTarget): string {
  return 'Player' in target ? `player:${target.Player}` : `walker:${target.Planeswalker}`
}

/** Whether two targets are the same player or the same planeswalker. */
export function sameTarget(a: AttackTarget, b: AttackTarget): boolean {
  return targetKey(a) === targetKey(b)
}

/** Every defender any attacker may attack, in the order they first appear. */
export function distinctTargets(attackers: readonly AttackerOption[]): AttackTarget[] {
  const seen = new Map<string, AttackTarget>()
  for (const attacker of attackers) {
    for (const target of attacker.defenders)
      if (!seen.has(targetKey(target))) seen.set(targetKey(target), target)
  }
  return [...seen.values()]
}

/** "1 attacker", "3 attackers". */
export function countOf(count: number, one: string, many = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`
}

/**
 * "2 attackers at Ana" when they all go to one defender, "3 attackers: 2 at Ana, 1 at Bo" when they do not (groups in
 * the order they were first chosen), "No attackers" for none.
 */
export function attackSummary(targets: readonly AttackTarget[], names: TargetNames): string {
  if (targets.length === 0) return 'No attackers'
  const groups = new Map<string, { target: AttackTarget; count: number }>()
  for (const target of targets) {
    const group = groups.get(targetKey(target))
    if (group === undefined) groups.set(targetKey(target), { target, count: 1 })
    else group.count += 1
  }
  const head = countOf(targets.length, 'attacker')
  const [only] = [...groups.values()]
  if (groups.size === 1 && only !== undefined) return `${head} at ${names.short(only.target)}`
  return `${head}: ${[...groups.values()].map((g) => `${g.count} at ${names.short(g.target)}`).join(', ')}`
}

/** One name per creature that stays unique when two share a name: "Elf", "Elf 1", "Elf 2". */
export function uniqueNames(items: readonly { id: ObjectId; name: string }[]): Map<ObjectId, string> {
  const total = new Map<string, number>()
  for (const { name } of items) total.set(name, (total.get(name) ?? 0) + 1)
  const seen = new Map<string, number>()
  const result = new Map<ObjectId, string>()
  for (const { id, name } of items) {
    if ((total.get(name) ?? 0) < 2) {
      result.set(id, name)
      continue
    }
    const nth = (seen.get(name) ?? 0) + 1
    seen.set(name, nth)
    result.set(id, `${name} ${nth}`)
  }
  return result
}

/** "3 blockers on 2 attackers", or "No blocks" for none. */
export function blockSummary(blockers: number, attackers: number): string {
  if (blockers === 0) return 'No blocks'
  return `${countOf(blockers, 'blocker')} on ${countOf(attackers, 'attacker')}`
}

/** The most names of attackers without a blocker the prompt says; the rest is a number. */
const UNBLOCKED_NAMES = 3

/** The attackers nobody blocks yet, equal names counted: "Not blocked yet: Goblin ×12, Orc."; nothing when none is left. */
export function unblockedText(names: readonly string[]): string {
  if (names.length === 0) return ''
  const counts = new Map<string, number>()
  for (const name of names) counts.set(name, (counts.get(name) ?? 0) + 1)
  const said = [...counts].map(([name, count]) => (count > 1 ? `${name} ×${count}` : name))
  const rest = said.length - UNBLOCKED_NAMES
  const list = rest > 1 ? [...said.slice(0, UNBLOCKED_NAMES), `${rest} more`] : said
  return ` Not blocked yet: ${list.join(', ')}.`
}

/** The blockers of each attacker, in the order the pairs were made; a pair is a blocker and its attacker. */
export function blockersByAttacker(
  pairs: Iterable<readonly [ObjectId, ObjectId]>,
): Map<ObjectId, ObjectId[]> {
  const grouped = new Map<ObjectId, ObjectId[]>()
  for (const [blocker, attacker] of pairs) {
    const list = grouped.get(attacker)
    if (list === undefined) grouped.set(attacker, [blocker])
    else list.push(blocker)
  }
  return grouped
}

const COUNT_WORDS = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten']

/** What an attacker that needs several blockers asks for: "two or more blockers". */
export function blockersNeeded(count: number): string {
  return `${COUNT_WORDS[count] ?? String(count)} or more blockers`
}

/** A battle in the attack prompt: "Invasion of Theros, battle protected by Bo", or "..., battle" while the view names no protector. */
export function battleName(
  name: string,
  protector: PlayerId | undefined,
  seatName: (seat: PlayerId) => string,
): string {
  return protector === undefined ? `${name}, battle` : `${name}, ${battleWords(seatName(protector))}`
}
