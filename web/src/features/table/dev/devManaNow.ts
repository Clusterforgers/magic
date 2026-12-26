/** `PlayerView.mana_now` of a made-up table, from what a tap of each permanent gives: the server counts a real one. */
import type { ManaNowView, ManaPartView, ObjectView, PlayerView } from '@/protocol/generated'
import { KINDS, tapYield } from '../manaMade'

/** The mana `player` can make with the untapped ones of `objects` and their pool; undefined for none. */
export function devManaNow(
  { seat, mana }: Pick<PlayerView, 'seat' | 'mana'>,
  objects: readonly ObjectView[],
): ManaNowView | undefined {
  const kinds: ManaNowView['kinds'] = [...mana.counts]
  const floating = mana.counts.reduce((sum, count) => sum + count, 0)
  const parts: ManaPartView[] = floating > 0 ? [{ from: 'Pool', mana: floating }] : []
  for (const object of objects) {
    const gives = object.controller === seat ? tapYield(object) : null
    if (gives === null || gives.most === 0) continue
    KINDS.forEach((kind, at) => {
      if (gives.kinds.includes(kind)) kinds[at] = (kinds[at] ?? 0) + gives.most
    })
    const land = object.types.includes('Land') && gives.most === 1
    const part = parts.find((one) => (land ? one.from === 'Lands' : one.name === object.name))
    if (part !== undefined) {
      part.count = (part.count ?? 0) + 1
      part.mana += gives.most
    } else if (land) parts.push({ from: 'Lands', count: 1, mana: gives.most })
    else parts.push({ from: 'Named', name: object.name, id: object.id, count: 1, mana: gives.most })
  }
  const total = parts.reduce((sum, part) => sum + part.mana, 0)
  return parts.length === 0 ? undefined : { total, kinds, parts }
}

/** `players` with the mana each can make at this table. */
export function withManaNow(players: readonly PlayerView[], objects: readonly ObjectView[]): PlayerView[] {
  return players.map((player) => {
    const now = devManaNow(player, objects)
    const bare = { ...player }
    delete bare.mana_now
    return now === undefined ? bare : { ...bare, mana_now: now }
  })
}
