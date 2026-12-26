/** The game log as the panel draws it: a line for every event worth one, and each round of priority passes folded into one line. */
import type { LogEntry } from '@/play/store'
import type { Event, EventView, ObjectId, PlayerId, PlayerView } from '@/protocol/generated'
import { commanderDamageLine } from './commander'
import { commanderHits } from './commanderLog'
import { abilityGranters, abilitySources, eventContexts, tokenCopies } from './eventContext'
import { branchLine, countedLine, describeEvent, joinWords, triggeredTimes } from './eventText'
import type { EventNames } from './eventText'
import { byHandLine, manualRun, manualText, remember } from './manual/manualLog'
import { payingEvents } from './logPaying'
import { foldRepeats } from './logRepeats'
import { sinceLastTurn } from './sinceTurn'
import { STEP_LABEL } from './turnText'
import { speak, voiced } from './speech'

/** What a line is: the head of a turn, the summary under it, the name of a step something happened in, or a line of play. */
export type LineKind = 'turn' | 'since' | 'step' | 'play'

/** One line of the folded log. */
export interface FoldedLine {
  kind: LineKind
  /** The position in the server's log of the event the line stands for (the first of a fold). */
  seq: number
  text: string
  /** Drawn quietly. */
  minor: boolean
  /** The seats that passed, in order, for a folded line of passes; empty for every other line. */
  passed: readonly PlayerId[]
  /** For a folded line of passes: the words that name the seats, which the line itself leaves to their colour dots. */
  spoken: string
  /** Set for a line that tells something a seat did by hand. */
  manual?: true
}

/** A line of the folded log that is no fold of passes. */
const lineOf = (seq: number, text: string, minor = false, kind: LineKind = 'play'): FoldedLine => ({
  seq,
  text,
  minor,
  kind,
  passed: [],
  spoken: '',
})

/** The causes of a move that a branch line counts, read in lower case ("destroyed"). */
const MOVED = ['Destroyed', 'Sacrificed', 'Exiled']

/** The events that mean something on the stack was passed over: it is about to resolve. */
const RESOLVES = ['ResolutionBegan', 'SpellResolved', 'ResolutionEnded'] as const

/** Whether an event is a source taking note of objects or values, shown to the viewer or not. */
const remembers = (event: EventView): boolean => {
  const inner = 'Public' in event ? event.Public : 'Hidden' in event ? event.Hidden : ''
  return typeof inner !== 'string' && 'Remembered' in inner
}

const resolves = (event: Event): boolean =>
  typeof event !== 'string' && RESOLVES.some((name) => name in event)

/** What `foldLog` needs to know about the table. */
export interface FoldOptions {
  /** The seats still in the game: a round in which all of them pass is "All pass". */
  seats: readonly PlayerId[]
  /** The players as the view shows them now, whose commander damage names the hits of commanders; none by default. */
  players?: readonly PlayerView[]
  /** The seat the viewer plays, whose lines read in second person ("You play Plains"); none for a spectator. */
  viewer?: PlayerId | null
}

/**
 * The lines of a log: one sentence for every event, except that a seat receiving priority says nothing and the passes
 * of a round of priority are one line naming the seats ("All pass", or "Bo and Cy pass" when an action cut the round
 * short). What only paid for a play is left out (`payingEvents`). A round in which everybody passed with nothing to resolve (a step that went by) is left out, since the next
 * step says it; so is a round that has no event after it yet, which waits for that event to say what it was.
 */
export function foldLog(log: readonly LogEntry[], given: EventNames, options: FoldOptions): FoldedLine[] {
  const sources = abilitySources(log.map((entry) => entry.event))
  const copies = tokenCopies(log.map((entry) => entry.event))
  const granters = abilityGranters(log.map((entry) => entry.event))
  const names: EventNames = {
    ...given,
    seat: voiced(given.seat, options.viewer),
    ability: (id) => given.ability?.(id) ?? sources.get(id),
    copy: (id) => given.copy?.(id) ?? copies.has(id),
    granter: (id) => given.granter?.(id) ?? granters.get(id),
  }
  const lines: FoldedLine[] = []
  let passed: PlayerId[] = []
  let first = 0
  const flush = (next: Event | undefined): void => {
    const run = passed
    passed = []
    if (run.length === 0) return
    const all = options.seats.every((seat) => run.includes(seat))
    if (all && (next === undefined || !resolves(next))) return
    const who = run.map((seat) => names.seat(seat))
    lines.push({
      seq: first,
      text: all ? 'All pass' : `${joinWords(who)} ${who.length === 1 ? 'passes' : 'pass'}`,
      minor: true,
      kind: 'play',
      passed: run,
      spoken: all ? `${joinWords(who)} pass` : '',
    })
  }
  const hits = commanderHits(
    log.map((entry) => entry.event),
    options.players ?? [],
  )
  const paying = payingEvents(log)
  const contexts = eventContexts(log.map((entry) => entry.event))
  // The events after a manual action that its sentence already tells.
  let told = 0
  // Where the lines of the running step of a resolution begin: what the step counted goes before them.
  let stepStart = 0
  // The spell or ability whose resolution began last, which names the counted line of a step hidden from the viewer.
  let began: ObjectId | undefined
  // Who controls each spell or ability put on the stack, whose counted reasons read from the viewer's side.
  const controllers = new Map<ObjectId, PlayerId>()
  const whose = (id: ObjectId | undefined): string | undefined => {
    const controller = id === undefined ? undefined : controllers.get(id)
    return controller === undefined || controller === options.viewer ? undefined : given.seat(controller)
  }
  // The line of the branch the running resolution took on how its spell was cast, and the cards its effects moved since.
  let branch: { line: FoldedLine; text: string; tally: Record<string, number> } | null = null
  const noteMoves = (view: Exclude<Event, string>): void => {
    if ('SpellCast' in view) controllers.set(view.SpellCast.object, view.SpellCast.player)
    if ('AbilityPutOnStack' in view)
      controllers.set(view.AbilityPutOnStack.object, view.AbilityPutOnStack.controller)
    if ('ResolutionEnded' in view) branch = null
    const cause = 'ZoneChanged' in view ? view.ZoneChanged.cause : 0
    if (branch === null || typeof cause !== 'string' || !MOVED.includes(cause)) return
    const moved = cause.toLowerCase()
    branch.tally[moved] = (branch.tally[moved] ?? 0) + 1
    branch.line.text = branchLine(branch.text, branch.tally)
  }
  // Where the lines of what the running resolution did begin.
  let opened = 0
  // How often each source triggered since, whose abilities have still to go on the stack.
  const due = new Map<ObjectId, number>()
  /** Whether `view` only repeats the lines before it: a trigger that goes on the stack at nothing, or the end of a
   * resolution that told what it did. */
  const repeats = (view: Exclude<Event, string>): boolean => {
    if ('AbilityTriggered' in view) {
      const { id } = view.AbilityTriggered.source
      due.set(id, (due.get(id) ?? 0) + 1)
    }
    if ('AbilityPutOnStack' in view) {
      const { source, cause, choices } = view.AbilityPutOnStack
      const waiting = due.get(source.id) ?? 0
      if (waiting > 0) due.set(source.id, waiting - 1)
      const aimed = cause !== undefined && (choices?.targets?.flat().length ?? 0) > 0
      return waiting > 0 && !aimed
    }
    return 'ResolutionEnded' in view && view.ResolutionEnded.outcome === 'Resolved' && lines.length > opened
  }
  // The last trigger line and how many times in a row its ability triggered, while no other line of play came between.
  let trigger: { at: number; text: string; count: number } | null = null
  log.forEach(({ seq, event, hostBefore }, index) => {
    if (told > 0) {
      told -= 1
      return
    }
    if (paying.has(index)) return
    const view = 'Public' in event ? event.Public : null
    if (view !== null && typeof view !== 'string' && 'PriorityGranted' in view) return
    // The cast line before it says how the spell was paid.
    if (view !== null && typeof view !== 'string' && 'SpellPaid' in view) return
    // What a source keeps in mind is bookkeeping: the lines of what it does with it tell the players.
    if (remembers(event)) return
    if (view !== null && typeof view !== 'string') noteMoves(view)
    // A step of a resolution is bookkeeping: the lines of what the step did tell it, after what it counted.
    const done =
      view !== null && typeof view !== 'string' && 'StepDone' in view
        ? view.StepDone
        : 'Hidden' in event && typeof event.Hidden !== 'string' && 'StepDone' in event.Hidden
          ? event.Hidden.StepDone
          : null
    if (done !== null) {
      const resolving = contexts[index]?.resolving ?? began
      const counted = countedLine(done.amounts, resolving, names, whose(resolving))
      if (counted !== null) {
        lines.splice(stepStart, 0, lineOf(seq, counted))
        trigger = null
      }
      if (done.branch !== undefined) {
        const line = lineOf(seq, done.branch)
        lines.push(line)
        branch = { line, text: done.branch, tally: {} }
        trigger = null
      }
      stepStart = lines.length
      return
    }
    if (view !== null && typeof view !== 'string' && 'PriorityPassed' in view) {
      if (passed.length === 0) first = seq
      if (!passed.includes(view.PriorityPassed.player)) passed.push(view.PriorityPassed.player)
      return
    }
    flush(view ?? undefined)
    if (view !== null && typeof view !== 'string' && repeats(view)) return
    if (view !== null && typeof view !== 'string' && 'StepBegan' in view) {
      const text = STEP_LABEL[view.StepBegan.step]
      lines.push(lineOf(seq, text, true, 'step'))
      return
    }
    const manual = manualRun(log, index)
    if (manual !== null) {
      told = manual.consumed
      lines.push({
        ...lineOf(
          seq,
          manualText(
            event,
            manual.from,
            remember(names, manual.names, manual.owners),
            manual.shown,
            manual.rolled,
          ),
        ),
        manual: true,
      })
      const entered = byHandLine(event, names)
      if (entered !== null) {
        lines.push({ ...lineOf(seq + 0.5, entered), manual: true })
      }
      return
    }
    const hit = hits.get(index)
    const line =
      hit === undefined
        ? describeEvent(event, names, contexts[index], hostBefore)
        : {
            text: commanderDamageLine(
              names.card(hit.source),
              hit.amount,
              names.seat(hit.player),
              hit.total,
              hit.lethal,
            ),
            minor: false,
          }
    const turn = view !== null && typeof view !== 'string' && 'TurnBegan' in view
    const triggered = view !== null && typeof view !== 'string' && 'AbilityTriggered' in view
    if (triggered && trigger !== null && trigger.text === line.text) {
      trigger.count += 1
      const kept = lines[trigger.at]
      if (kept !== undefined) kept.text = triggeredTimes(trigger.text, trigger.count)
      return
    }
    if (triggered) trigger = { at: lines.length, text: line.text, count: 1 }
    else if (!line.minor) trigger = null
    lines.push(lineOf(seq, line.text, line.minor, turn ? 'turn' : 'play'))
    if (turn && options.viewer != null && view.TurnBegan.active === options.viewer) {
      const since = sinceLastTurn(log, index, names, options.viewer)
      if (since.length > 0) lines.push(lineOf(seq + 0.01, 'Since your last turn', false, 'since'))
      since.forEach((text, place) => lines.push(lineOf(seq + 0.02 + place / 1000, text, false, 'since')))
    }
    if (view !== null && typeof view !== 'string' && 'ResolutionBegan' in view) {
      began = view.ResolutionBegan.object
      stepStart = lines.length
      opened = lines.length
    }
    const byHand = byHandLine(event, names)
    // Half a step after its event: a line of its own that keeps the keys of the lines unique.
    if (byHand !== null) {
      lines.push({ ...lineOf(seq + 0.5, byHand), manual: true })
    }
  })
  flush(undefined)
  return foldRepeats(withoutEmptySteps(lines)).map((line) => ({
    ...line,
    text: speak(line.text),
    spoken: speak(line.spoken),
  }))
}

/**
 * `lines` without the steps nothing was read in: a step line stays, as the heading of what follows it, only while a
 * line of play that is not minor comes before the next step or turn. The turn heads say where the game is, so the
 * Upkeep and the End step of a turn in which nothing happened are not lines at all.
 */
export function withoutEmptySteps(lines: readonly FoldedLine[]): FoldedLine[] {
  return lines.filter((line, index) => {
    if (line.kind !== 'step') return true
    for (let at = index + 1; at < lines.length; at += 1) {
      const next = lines[at]
      if (next === undefined || next.kind !== 'play') return false
      if (!next.minor) return true
    }
    return false
  })
}
