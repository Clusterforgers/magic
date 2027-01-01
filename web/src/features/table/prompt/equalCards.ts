/**
 * Equal cards in a choice of cards (`docs/ui-design.md`, Flows of several steps, rule 7): cards that nothing tells apart
 * for the player stand once with their count, 25 Forests in a library or five untapped Thopters to sacrifice. A card of
 * the same name that differs (tapped, a counter, an attachment, a printing its owner picked) stands apart and says how.
 */
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { faceOf } from '../group'
import { uniqueNames } from './combatText'
import { shownTwins, twinFacts } from './twins'

/** The views of the cards on offer. */
export type Views = ReadonlyMap<ObjectId, ObjectView | undefined>

/** Cards drawn as one, in the order offered. */
export interface EqualCards {
  /** The first of them, whose picture stands for all. */
  head: ObjectId
  ids: readonly ObjectId[]
}

/** Equal for the player exactly when this is equal: what the face shows, where the card is, and which printing it is. */
function equalKey(object: ObjectView): string {
  const permanent = object.permanent
  // Only a creature is held back by summoning sickness that a player would weigh.
  const sick = permanent?.summoning_sick === true && object.types.includes('Creature')
  const shown = permanent === null ? object : { ...object, permanent: { ...permanent, summoning_sick: sick } }
  return JSON.stringify([
    faceOf(shown),
    object.zone,
    object.identity?.oracle_id ?? null,
    object.identity?.printing_id ?? null,
    object.modifiers ?? null,
    object.granted ?? null,
    object.note ?? null,
    object.paired_with ?? null,
    object.exiled_with ?? null,
    permanent?.doors ?? null,
    permanent?.exerted === true,
  ])
}

/**
 * The cards of `ids` with equal ones together, each group at the place of its first card. A card the view does not hold
 * stands alone, and so does one with a word of its own in this choice (`badges`).
 */
export function equalCards(
  ids: readonly ObjectId[],
  objects: Views,
  badges?: ReadonlyMap<ObjectId, string>,
): EqualCards[] {
  const groups = new Map<string, ObjectId[]>()
  for (const id of ids) {
    const object = objects.get(id)
    const key = object === undefined ? `#${id}` : `${badges?.get(id) ?? ''}|${equalKey(object)}`
    const group = groups.get(key)
    if (group === undefined) groups.set(key, [id])
    else group.push(id)
  }
  return [...groups.values()].map((group) => ({ head: group[0] ?? 0, ids: group }))
}

/** The name of every card: equal cards share one, and only names with several groups are numbered, by group. */
export function equalNames(
  groups: readonly EqualCards[],
  nameOf: (id: ObjectId) => string,
): Map<ObjectId, string> {
  const heads = uniqueNames(groups.map(({ head }) => ({ id: head, name: nameOf(head) })))
  return new Map(
    groups.flatMap(({ head, ids }) => ids.map((id) => [id, heads.get(head) ?? nameOf(id)] as const)),
  )
}

/** What tells each group from the others of its name, by its first card: "tapped", "1 +1/+1 counter", "another printing". */
export function apartWords(
  groups: readonly EqualCards[],
  objects: Views,
  nameOf: (id: ObjectId) => string | undefined = (id) => objects.get(id)?.name,
): Map<ObjectId, string> {
  const every = new Map(groups.map(({ head }, at) => [head, at + 1] as const))
  const words = new Map<ObjectId, string>()
  const apart = [...shownTwins(every, objects).keys()]
  const printings = new Map<string, Set<string>>()
  for (const id of apart) {
    const object = objects.get(id)
    if (object === undefined) continue
    const seen = printings.get(object.name) ?? new Set<string>()
    // The first printing of a name needs no word; the later ones are "another printing".
    const printing = object.identity?.printing_id ?? ''
    const facts = twinFacts(object, nameOf)
    if (object.permanent?.summoning_sick === true && object.types.includes('Creature')) {
      facts.push('summoning sick')
    }
    const held = (object.exiled_with ?? []).map((card) => nameOf(card) ?? 'a card')
    if (held.length > 0) facts.push(`exiled ${held.join(' and ')}`)
    if (seen.size > 0 && !seen.has(printing)) facts.push('another printing')
    seen.add(printing)
    printings.set(object.name, seen)
    if (facts.length > 0) words.set(id, facts.join(', '))
  }
  return words
}

/** What a press on a group does: the card it puts in the choice or takes back. */
export function pressedOf(
  { ids }: EqualCards,
  chosen: readonly ObjectId[],
  open: (id: ObjectId) => boolean,
  single: boolean,
): ObjectId | undefined {
  const taken = ids.filter((id) => chosen.includes(id))
  if (single && taken.length > 0) return taken[0]
  return ids.find((id) => !chosen.includes(id) && open(id)) ?? taken.at(-1)
}

/** The zones a choice may span, the one whose cards need no word first. */
const ZONE_WORDS = [
  ['Battlefield', 'battlefield'],
  ['Library', 'library'],
  ['Hand', 'hand'],
  ['Graveyard', 'graveyard'],
  ['Exile', 'exile'],
  ['Command', 'command zone'],
] as const

const zoneKey = (object: ObjectView | undefined): string | undefined =>
  object === undefined
    ? undefined
    : typeof object.zone === 'string'
      ? object.zone
      : Object.keys(object.zone)[0]

/**
 * Where each card of a choice lies that spans several zones ("graveyard" beside the cards of a library), but for the
 * cards of the first of them; empty for a choice within one zone, whose question names it.
 */
export function zoneWords(ids: readonly ObjectId[], objects: Views): Map<ObjectId, string> {
  const there = ZONE_WORDS.filter(([zone]) => ids.some((id) => zoneKey(objects.get(id)) === zone))
  const words = new Map<string, string>(there.slice(1))
  return new Map(
    ids.flatMap((id) => {
      const word = words.get(zoneKey(objects.get(id)) ?? '')
      return word === undefined ? [] : [[id, word] as const]
    }),
  )
}
