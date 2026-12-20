/**
 * Folding a crowded stack: items next to each other that are the same ability of the same source with the same text
 * (a board of triggers), or copies of the same spell, make one group with a count. Pure.
 */
import type { ObjectId, ObjectView } from '@/protocol/generated'

/** Items of the stack that show as one chip or row, top first. */
export interface StackGroup {
  /** Stable while the bottom member stays: the top ones resolve first. */
  key: string
  /** The members, top first; the first is the one that resolves first and stands for the group. */
  ids: readonly ObjectId[]
}

/**
 * What makes two items one: abilities of a source with the same text that triggered on the same things, or copies of
 * a spell, of one controller.
 */
function foldKey(object: ObjectView | undefined): string | null {
  if (object === undefined) return null
  const shared = `${object.controller}|${object.name}|${object.rules_text ?? ''}`
  if (object.kind === 'Ability')
    return `ability|${object.source ?? ''}|${shared}|${JSON.stringify(object.trigger ?? null)}`
  if (object.copy !== undefined) return `copy|${object.kind ?? 'Card'}|${shared}`
  return null
}

/** The stack, top first, with each run of items that fold together as one group; any other item is a group of one. */
export function groupStack(
  ids: readonly ObjectId[],
  objectsById: Readonly<Record<ObjectId, ObjectView | undefined>>,
): StackGroup[] {
  const groups: { fold: string | null; ids: ObjectId[] }[] = []
  for (const id of ids) {
    const fold = foldKey(objectsById[id])
    const last = groups.at(-1)
    if (last !== undefined && fold !== null && last.fold === fold) last.ids.push(id)
    else groups.push({ fold, ids: [id] })
  }
  return groups.map((group) => ({ key: String(group.ids.at(-1)), ids: group.ids }))
}

/**
 * How many chips of a list fit: `ends` are the far edges of the chips from the list's start, in order (their right
 * edges in a row, their bottoms in a column), and `room` is the list's own width or height without the "+N more"
 * button. All of them where they fit `room`, else the ones that fit beside the button, which takes `button` of it.
 * The first chip always counts, so the top of the stack is never folded away.
 */
export function chipsThatFit(ends: readonly number[], room: number, button = 0): number {
  if (ends.every((end) => end <= room + 0.5)) return ends.length
  const beside = ends.findIndex((end) => end > room - button + 0.5)
  return Math.max(1, beside)
}

/**
 * The count of chips to draw after a measure gave `measured` while `drawn` is drawn: `measured`, unless this burst of
 * renders drew it already, which means two counts alternate (each one's layout measures the other); then the smaller,
 * which runs out of no room. `tried` collects the counts the burst drew.
 */
export function settledFit(drawn: number, measured: number, tried: Set<number>): number {
  tried.add(drawn)
  return measured !== drawn && tried.has(measured) ? Math.min(drawn, measured) : measured
}
