/**
 * Equal creatures in combat: which of them the table may draw as one pile while attackers or blockers are declared, and
 * how a group of them is shared among the players it may attack.
 */
import type { AttackerOption, AttackTarget, BlockerOption, ObjectId } from '@/protocol/generated'
import { targetKey } from './combatText'

/** The pile each creature stands in: the creatures of one stack with the same pile are drawn and pressed as one. */
export type Piles = ReadonlyMap<ObjectId, string>

/** No piles: every marked card is drawn alone. */
export const NO_PILES: Piles = new Map()

/** What sets a creature apart from its equals in the declaration; null when it is always chosen alone. */
function kindOf(option: AttackerOption): string | null {
  const alone = option.exert === true || option.banding === true || (option.r114_enlist ?? []).length > 0
  return alone ? null : JSON.stringify([option.defenders.map(targetKey), option.tax ?? [], option.life ?? []])
}

/**
 * The pile of each creature that may attack: those that may attack the same players at the same price and have the same
 * place in the attack (`chosen`, none for one that stays home). A creature with a choice of its own (exert, enlist),
 * one that must attack, and all of them once one may form a band, stand alone.
 */
export function pilesOf(
  attackers: readonly AttackerOption[],
  required: readonly ObjectId[],
  chosen: ReadonlyMap<ObjectId, AttackTarget>,
): Piles {
  if (attackers.some((option) => option.banding === true)) return NO_PILES
  const piles = new Map<ObjectId, string>()
  for (const option of attackers) {
    const kind = kindOf(option)
    if (kind === null || option.defenders.length === 0 || required.includes(option.object)) continue
    const target = chosen.get(option.object)
    piles.set(option.object, `${target === undefined ? 'home' : targetKey(target)} ${kind}`)
  }
  return piles
}

/** The blocks a declaration has so far, as its piles need them. */
export interface BlocksSoFar {
  /** The creatures that block, are blocked, are being asked about or carry a rule of their own: each stands alone. */
  alone: ReadonlySet<ObjectId>
  /** The attackers the blocker chosen now may block. */
  choices: readonly ObjectId[]
}

/**
 * The pile of each creature while blockers are declared: the free ones that may block the same attackers, and the
 * attackers nobody blocks yet, by whether they can be chosen now.
 */
export function blockPilesOf(
  blockers: readonly BlockerOption[],
  attackers: readonly ObjectId[],
  { alone, choices }: BlocksSoFar,
): Piles {
  const piles = new Map<ObjectId, string>()
  for (const id of attackers)
    piles.set(id, alone.has(id) ? `#${id}` : choices.includes(id) ? 'to block' : 'unblocked')
  for (const { object, can_block } of blockers)
    piles.set(object, alone.has(object) ? `#${object}` : `free ${can_block.join()}`)
  return piles
}

/** The creatures of `ids` by what they attack, in the order of `defenders`. */
const at = (
  ids: readonly ObjectId[],
  chosen: ReadonlyMap<ObjectId, AttackTarget>,
  target: AttackTarget,
): ObjectId[] =>
  ids.filter((id) => {
    const to = chosen.get(id)
    return to !== undefined && targetKey(to) === targetKey(target)
  })

/** How many of `ids` attack `target`. */
export const countAt = (
  ids: readonly ObjectId[],
  chosen: ReadonlyMap<ObjectId, AttackTarget>,
  target: AttackTarget,
): number => at(ids, chosen, target).length

/** One more of `ids` at `target`: one that stays home, else one from the defender the most others attack, the last of several. */
export function oneMore(
  ids: readonly ObjectId[],
  chosen: ReadonlyMap<ObjectId, AttackTarget>,
  target: AttackTarget,
  defenders: readonly AttackTarget[],
): ObjectId | undefined {
  const home = ids.find((id) => !chosen.has(id))
  if (home !== undefined) return home
  let most: ObjectId[] = []
  for (const other of defenders) {
    if (targetKey(other) === targetKey(target)) continue
    const there = at(ids, chosen, other)
    if (there.length >= most.length) most = there
  }
  return most.at(-1)
}

/** One of `ids` that attacks `target` and may stay home instead. */
export const oneLess = (
  ids: readonly ObjectId[],
  chosen: ReadonlyMap<ObjectId, AttackTarget>,
  target: AttackTarget,
): ObjectId | undefined => at(ids, chosen, target).at(-1)

/** `ids` shared evenly among `defenders`, each an unbroken run; the first ones take what is left over. */
export function shared(
  ids: readonly ObjectId[],
  defenders: readonly AttackTarget[],
): Map<ObjectId, AttackTarget> {
  const out = new Map<ObjectId, AttackTarget>()
  const each = Math.floor(ids.length / defenders.length)
  let from = 0
  defenders.forEach((target, index) => {
    const take = each + (index < ids.length % defenders.length ? 1 : 0)
    for (const id of ids.slice(from, from + take)) out.set(id, target)
    from += take
  })
  return out
}
