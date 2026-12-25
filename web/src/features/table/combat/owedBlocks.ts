import type { BlockOptions, ObjectId } from '@/protocol/generated'

/**
 * The chosen blocks with those the rules add: a creature listed several times under `required` blocks that many of its
 * attackers (CR 509.1c), each with room for it and the blockers it needs. A creature that blocks nothing yet adds none.
 */
export function withOwedBlocks(
  options: BlockOptions,
  chosen: Iterable<readonly [ObjectId, ObjectId]>,
): [ObjectId, ObjectId][] {
  const blocks = [...chosen].map(([blocker, attacker]): [ObjectId, ObjectId] => [blocker, attacker])
  const minimum = new Map(options.min_blockers ?? [])
  const maximum = new Map(options.max_blockers ?? [])
  const next = (): [ObjectId, ObjectId] | undefined => {
    for (const option of options.blockers) {
      const listed = (options.required ?? []).filter((object) => object === option.object).length
      const held = blocks.filter(([blocker]) => blocker === option.object).map(([, attacker]) => attacker)
      if (held.length === 0 || held.length >= Math.min(listed, (option.extra ?? 0) + 1)) continue
      const open = option.can_block.find((attacker) => {
        const by = blocks.filter(([, at]) => at === attacker).length
        return (
          !held.includes(attacker) &&
          by < (maximum.get(attacker) ?? Infinity) &&
          by + 1 >= (minimum.get(attacker) ?? 1)
        )
      })
      if (open !== undefined) return [option.object, open]
    }
    return undefined
  }
  for (let owed = next(); owed !== undefined; owed = next()) blocks.push(owed)
  return blocks
}
