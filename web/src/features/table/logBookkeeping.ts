/** Which events of the log are the game's own housekeeping, which nobody at a table says aloud and another line or the table already shows. */
import type { LogEntry } from '@/play/store'
import type { Event, HiddenEvent, ObjectId } from '@/protocol/generated'

/** Housekeeping by its kind alone: ends of effects, the marks of a phase, what an answer or the next event says again. */
const QUIET = [
  'EffectExpired',
  'RuleExpired',
  'TriggersOrdered',
  'DamageAssigned',
  'MulliganDeclared',
  'FailedDrawsChecked',
  'NothingToDo',
  'ObjectLeftGame',
  'DelayedTriggerCreated',
  'DelayedTriggerExpired',
] as const
const MARKS: readonly Event[] = ['MulliganPhaseBegan', 'MulliganPhaseEnded', 'CombatEnded', 'DamageCleared']

/** A hidden card that leaves with its owner, or a choice whose outcome is all the viewer learns. */
const hiddenQuiet = (event: HiddenEvent): boolean => typeof event === 'string' || 'ChoiceMade' in event

/** How far after its move a permanent's own line of how it enters may stand. */
const ENTERS_WITHIN = 8

/** Whether the line that `object` enters tapped follows its move at `at`, which says all the move does. */
const entersAfter = (log: readonly LogEntry[], at: number, object: ObjectId): boolean =>
  log.slice(at + 1, at + 1 + ENTERS_WITHIN).some(({ event }) => {
    const next = 'Public' in event ? event.Public : ''
    return (
      typeof next !== 'string' && 'Entered' in next && next.Entered.object === object && next.Entered.tapped
    )
  })

/** The public event `steps` after `at` that is more than a bare mark, or null. */
const nearBy = (log: readonly LogEntry[], at: number, steps: number): Exclude<Event, string> | null => {
  const view = log[at + steps]?.event
  return view === undefined || !('Public' in view) || typeof view.Public === 'string' ? null : view.Public
}

/** Whether the line after `at` names the card just found, or the line before it the Clue an investigation made. */
const saidBeside = (event: Exclude<Event, string>, log: readonly LogEntry[], at: number): boolean => {
  if ('CardsFound' in event) {
    const next = nearBy(log, at, 1)
    return next !== null && 'ZoneChanged' in next && event.CardsFound.cards.includes(next.ZoneChanged.object)
  }
  if (!('Investigated' in event)) return false
  const before = nearBy(log, at, -1)
  return before !== null && 'TokenCreated' in before
}

/**
 * The places in `log` that the panel leaves out: what untaps in the untap step, mana that empties with nothing kept, the
 * end of combat and of effects, damage assigned (it is dealt right after), the cards that leave with a player, a
 * trigger set up for later (it is told when it triggers), a move to the battlefield whose next line says how it enters
 * (`entersAfter`), cards found or a Clue made that the line beside it names (`saidBeside`), and that a spell resolved where the line of its resolution said so.
 */
export function bookkeepingEvents(log: readonly LogEntry[]): ReadonlySet<number> {
  const places = new Set<number>()
  const resolving = new Set<ObjectId>()
  let untapping = false
  log.forEach(({ event: view }, at) => {
    if ('Hidden' in view) {
      if (hiddenQuiet(view.Hidden)) places.add(at)
      return
    }
    const event = view.Public
    if (typeof event === 'string') {
      if (MARKS.includes(event)) places.add(at)
      return
    }
    if ('TurnBegan' in event) untapping = true
    else if ('StepBegan' in event) untapping = event.StepBegan.step === 'Untap'
    else if ('PriorityGranted' in event) untapping = false
    else if ('ResolutionBegan' in event) resolving.add(event.ResolutionBegan.object)
    const said =
      QUIET.some((kind) => kind in event) ||
      (untapping && 'PermanentUntapped' in event) ||
      ('ManaPoolEmptied' in event &&
        !event.ManaPoolEmptied.becomes &&
        (event.ManaPoolEmptied.kept?.length ?? 0) === 0) ||
      ('ZoneChanged' in event &&
        event.ZoneChanged.to === 'Battlefield' &&
        entersAfter(log, at, event.ZoneChanged.object)) ||
      saidBeside(event, log, at) ||
      ('SpellResolved' in event && resolving.has(event.SpellResolved.object)) ||
      ('ResolutionEnded' in event &&
        event.ResolutionEnded.outcome === 'Resolved' &&
        resolving.has(event.ResolutionEnded.object))
    if (said) places.add(at)
  })
  return places
}
