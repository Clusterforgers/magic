/** "Next time this card does something": the next step whose log says anything of note about a card. */
import { describeEvent } from '@/features/table/eventText'
import type { EventBatch, ObjectId } from '@/protocol/generated'

/** Whether a line of the log about `step` names `card` or an ability of it; the quiet lines (taps, mana) do not count. */
function names(step: EventBatch, card: ObjectId, sources: ReadonlyMap<ObjectId, ObjectId>): boolean {
  let said = false
  const hear = (id: ObjectId): string => {
    if (id === card || sources.get(id) === card) said = true
    return 'a card'
  }
  return step.events.some((event) => {
    said = false
    // The log's own words decide what counts: whatever card a line names is asked for by its id.
    const line = describeEvent(event, {
      seat: () => 'a player',
      card: hear,
      ability: (id) => sources.get(id),
    })
    return said && !line.minor
  })
}

/** The first step after `after` in which `card` does something; null when none of `steps` holds one. */
export function nextAction(steps: readonly EventBatch[], card: ObjectId, after: number): number | null {
  const sources = new Map<ObjectId, ObjectId>()
  for (const [at, step] of steps.entries()) {
    for (const object of step.objects) {
      if (object.source !== undefined && object.source !== null) sources.set(object.id, object.source)
    }
    if (at > after && names(step, card, sources)) return at
  }
  return null
}
