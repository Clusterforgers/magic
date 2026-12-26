/** Which events of the log only say how a play was paid or that attacking taps: the line of the play says enough. */
import type { LogEntry } from '@/play/store'
import type { Event, ObjectId } from '@/protocol/generated'

/** How many events before a mana ability or an activation its own tap and mana may stand. */
const BACK_MOST = 8

type Told = Exclude<Event, string>

const told = (entry: LogEntry | undefined): Told | null =>
  entry !== undefined && 'Public' in entry.event && typeof entry.event.Public !== 'string'
    ? entry.event.Public
    : null

/**
 * The places in `log` that the panel leaves out: mana spent, a mana ability with the tap and the mana it made, the tap
 * an activated ability cost, and the taps of declared attackers. Mana a spell or a trigger made stays, as does what was
 * sacrificed.
 */
export function payingEvents(log: readonly LogEntry[]): ReadonlySet<number> {
  const places = new Set<number>()
  const back = (from: number, source: ObjectId, mana: boolean): void => {
    for (let at = from - 1; at >= 0 && at >= from - BACK_MOST; at -= 1) {
      const event = told(log[at])
      if (event === null) continue
      if ('ManaAbilityActivated' in event || 'StepBegan' in event) return
      if ('PermanentTapped' in event && event.PermanentTapped.object === source) {
        places.add(at)
        return
      }
      if (mana && 'ManaAdded' in event && event.ManaAdded.source === source) places.add(at)
    }
  }
  let attackers = new Set<ObjectId>()
  log.forEach((entry, at) => {
    const event = told(entry)
    if (event === null) return
    if ('ManaSpent' in event) places.add(at)
    else if ('ManaAbilityActivated' in event) {
      places.add(at)
      back(at, event.ManaAbilityActivated.source.id, true)
    } else if ('AbilityActivated' in event) back(at, event.AbilityActivated.source.id, false)
    else if ('AttackersDeclared' in event)
      attackers = new Set(event.AttackersDeclared.attackers.map(([id]) => id))
    else if ('StepBegan' in event) attackers = new Set()
    else if ('PermanentTapped' in event && attackers.delete(event.PermanentTapped.object)) places.add(at)
  })
  return places
}
