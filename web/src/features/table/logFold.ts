/** The game log as the panel draws it: a line for every event worth one, and the passes of a round cut short as one line. */
import type { LogEntry } from '@/play/store'
import type { Event, EventView, ObjectId, PlayerId, PlayerView, Zone } from '@/protocol/generated'
import { commanderDamageLine } from './commander'
import { commanderHits } from './commanderLog'
import { abilityGranters, abilitySources, eventContexts, tokenCopies } from './eventContext'
import { branchLine, countedLine, describeEvent, triggeredTimes, triggerTargets } from './eventText'
import { joinWords } from './nameWords'
import type { EventNames } from './eventText'
import { byHandLine, manualRun, manualText, remember } from './manual/manualLog'
import { bookkeepingEvents } from './logBookkeeping'
import { payingEvents } from './logPaying'
import { foldRepeats } from './logRepeats'
import { roundLines, sinceLastTurn } from './sinceTurn'
import type { Round } from '@/play/round'
import { STEP_LABEL } from './turnText'
import { sentenceCase, speak, voiced } from './speech'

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
  /** For a folded line of passes: words read aloud after it that the line itself leaves to the colour dots; empty else. */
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

/** The summaries of a table by the line of the turn they opened: their lines, and the oldest line the log had then. */
export type Summaries = Map<number, { first: number; lines: readonly string[] }>

/** Whether an event is a source taking note of objects or values, shown to the viewer or not. */
const remembers = (event: EventView): boolean => {
  const inner = 'Public' in event ? event.Public : 'Hidden' in event ? event.Hidden : ''
  return typeof inner !== 'string' && 'Remembered' in inner
}

/** Whether an event is a card drawn, by the viewer or by another. */
const draws = (event: EventView): boolean => {
  const inner = 'Public' in event ? event.Public : event.Hidden
  return typeof inner !== 'string' && 'CardDrawn' in inner
}

/** The source of the ability, or the spell, that the line of `event` puts on the stack. */
const putBy = (event: Exclude<Event, string>): ObjectId | undefined =>
  'SpellCast' in event
    ? event.SpellCast.object
    : 'AbilityActivated' in event
      ? event.AbilityActivated.source.id
      : 'AbilityTriggered' in event
        ? event.AbilityTriggered.source.id
        : undefined

/** What `foldLog` needs to know about the table. */
export interface FoldOptions {
  /** The seats still in the game: a round in which all of them pass is not told. */
  seats: readonly PlayerId[]
  /** The players as the view shows them now, whose commander damage names the hits of commanders; none by default. */
  players?: readonly PlayerView[]
  /** The seat the viewer plays, whose lines read in second person ("You play Plains"); none for a spectator. */
  viewer?: PlayerId | null
  /** The summaries told so far, by the line of the turn they opened; one stays as it was once the log drops lines it was read from. */
  summaries?: Summaries | undefined
  /** What the page gathered of the round before the viewer's turn `turn`, which may be longer than the log. */
  live?: { turn: number; round: Round } | undefined
  /** The words over each turn by the place of its event (`turnHeads`); a turn without any is told by its number. */
  heads?: ReadonlyMap<number, string>
}

/** Whether the team declared its attack after the head's choice at `index`: the declaration names everybody's attackers. */
function declares(log: readonly LogEntry[], index: number): boolean {
  for (const { event } of log.slice(index + 1)) {
    if (!('Public' in event) || typeof event.Public === 'string') continue
    if ('AttackersDeclared' in event.Public) return true
    if ('StepBegan' in event.Public || 'AttackChoicesRefused' in event.Public) return false
  }
  return false
}

/**
 * The lines of a log: one sentence for every event that is news at the table. What only paid for a play is left out
 * (`payingEvents`), and so is the game's own housekeeping (`bookkeepingEvents`). A seat receiving priority says nothing,
 * a round everybody passed says nothing (what resolves or the next step says it), and a round an action cut short is one
 * line naming the seats that passed ("Bo and Cy pass").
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
    fall: (seat) => options.players?.find((player) => player.seat === seat)?.fall,
  }
  const lines: FoldedLine[] = []
  let passed: PlayerId[] = []
  let first = 0
  const flush = (): void => {
    const run = passed
    passed = []
    if (run.length === 0) return
    const all = options.seats.every((seat) => run.includes(seat))
    // What all passed on resolves, or the step ends: the next line says which.
    if (all) return
    const who = run.map((seat) => names.seat(seat))
    lines.push({
      seq: first,
      text: `${joinWords(who)} ${who.length === 1 ? 'passes' : 'pass'}`,
      minor: true,
      kind: 'play',
      passed: run,
      spoken: '',
    })
  }
  const hits = commanderHits(
    log.map((entry) => entry.event),
    options.players ?? [],
  )
  const paying = payingEvents(log)
  const bookkeeping = bookkeepingEvents(log)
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
  // The counted lines the running resolution has said: an effect that reads the same number twice says it once.
  const counts = new Set<string>()
  // Who played, cast, activated or triggered last: what enters under their control needs no word of it.
  let actor: PlayerId | undefined
  // What moved to the battlefield without a line of its own, as the line of how it enters follows.
  const arrived = new Set<ObjectId>()
  // The line of the branch the running resolution took on how its spell was cast, and the cards its effects moved since.
  let branch: { line: FoldedLine; text: string; tally: Record<string, number> } | null = null
  // Where each card last went, for a commander its owner leaves there.
  const lies = new Map<ObjectId, Zone>()
  const noteMoves = (view: Exclude<Event, string>): void => {
    if ('ZoneChanged' in view) lies.set(view.ZoneChanged.object, view.ZoneChanged.to)
    if ('SpellCast' in view) controllers.set(view.SpellCast.object, view.SpellCast.player)
    if ('AbilityPutOnStack' in view)
      controllers.set(view.AbilityPutOnStack.object, view.AbilityPutOnStack.controller)
    if ('LandPlayed' in view) actor = view.LandPlayed.player
    if ('SpellCast' in view) actor = view.SpellCast.player
    if ('AbilityActivated' in view) actor = view.AbilityActivated.player
    if ('ResolutionBegan' in view) actor = controllers.get(view.ResolutionBegan.object)
    if ('ResolutionEnded' in view) branch = null
    if ('ResolutionBegan' in view) counts.clear()
    const cause = 'ZoneChanged' in view ? view.ZoneChanged.cause : 0
    if (branch === null || typeof cause !== 'string' || !MOVED.includes(cause)) return
    const moved = cause.toLowerCase()
    branch.tally[moved] = (branch.tally[moved] ?? 0) + 1
    branch.line.text = branchLine(branch.text, branch.tally)
  }
  // Where the lines of what the running resolution did begin, where the line that it resolves stands, and that line
  // while it is held back: right under the cast or the trigger it is of, only a resolution that does nothing else says so.
  let opened = 0
  let head: number | null = null
  let held: FoldedLine | null = null
  // The cards one player discards one after the other, which are one line.
  let discard: { at: number; player: PlayerId; cards: ObjectId[] } | null = null
  // The source of the ability or the spell that the line at `at` puts on the stack.
  let put: { at: number; id: ObjectId } | null = null
  // The last trigger line and how many times in a row its ability triggered, while no other line of play came between.
  let trigger: { at: number; text: string; count: number } | null = null
  // How often each source triggered since, whose abilities have still to go on the stack.
  const due = new Map<ObjectId, number>()
  // The cards whose rules to apply by hand have been told.
  const rulesTold = new Set<ObjectId>()
  // The sources of the abilities activated since the last priority, which their own lines have told with their targets.
  const activated = new Set<ObjectId>()
  /** Whether `view` only repeats the lines before it: a trigger that goes on the stack at nothing, an activated ability
   * that does. */
  const repeats = (view: Exclude<Event, string>): boolean => {
    if ('AbilityActivated' in view) activated.add(view.AbilityActivated.source.id)
    if ('AbilityTriggered' in view) {
      const { id } = view.AbilityTriggered.source
      due.set(id, (due.get(id) ?? 0) + 1)
    }
    if ('AbilityPutOnStack' in view) {
      const { source, cause, choices } = view.AbilityPutOnStack
      if (cause === undefined && activated.delete(source.id)) return true
      const waiting = due.get(source.id) ?? 0
      if (waiting > 0) due.set(source.id, waiting - 1)
      const aimed = cause !== undefined && (choices?.targets?.flat().length ?? 0) > 0
      // What a trigger targets joins its own line while that is the last one.
      const kept = trigger?.count === 1 && put?.id === source.id ? lines[trigger.at] : undefined
      if (aimed && kept !== undefined && kept === lines.at(-1)) {
        kept.text += triggerTargets(view.AbilityPutOnStack, names)
        trigger = null
        return true
      }
      return waiting > 0 && !aimed
    }
    return false
  }
  /** Takes back the line that something resolves where it turns out to do nothing. */
  const undone = (view: Exclude<Event, string>): void => {
    const nothing =
      'ConditionsFailed' in view ||
      ('ResolutionEnded' in view && ['Fizzled', 'Lapsed', 'Countered'].includes(view.ResolutionEnded.outcome))
    if (!nothing) return
    held = null
    if (head !== null && lines.length === head + 1) lines.pop()
  }
  log.forEach(({ seq, event, hostBefore }, index) => {
    if (told > 0) {
      told -= 1
      return
    }
    const view = 'Public' in event ? event.Public : null
    if (paying.has(index) || bookkeeping.has(index)) {
      if (view !== null && typeof view !== 'string') {
        noteMoves(view)
        if ('ZoneChanged' in view) arrived.add(view.ZoneChanged.object)
        if ('ResolutionEnded' in view && held !== null && lines.length === opened) lines.push(held)
        if ('ResolutionEnded' in view) held = null
      }
      return
    }
    // The option by its place, whose words follow in a note of their own.
    if (view !== null && typeof view !== 'string' && 'ChoiceMade' in view) {
      const next = log[index + 1]?.event
      if (
        next !== undefined &&
        'Public' in next &&
        typeof next.Public !== 'string' &&
        'OptionTaken' in next.Public
      )
        return
    }
    if (view !== null && typeof view !== 'string' && 'PriorityGranted' in view) {
      activated.clear()
      return
    }
    // The cast line before it says how the spell was paid.
    if (view !== null && typeof view !== 'string' && 'SpellPaid' in view) return
    if (view !== null && typeof view !== 'string' && 'AttackersChosen' in view) {
      if (view.AttackersChosen.attackers.length === 0 || declares(log, index)) return
    }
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
      if (counted !== null && !counts.has(counted)) {
        counts.add(counted)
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
    flush()
    if (view !== null && typeof view !== 'string') {
      if (repeats(view)) return
      undone(view)
    }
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
      const entered = byHandLine(event, names, rulesTold)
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
    if (view !== null && typeof view !== 'string' && 'CommanderStayed' in view) {
      const { object } = view.CommanderStayed
      const zone = lies.get(object)
      if (zone === 'Exile') line.text = `${names.card(object)} stays in exile`
      else if (typeof zone === 'object' && 'Graveyard' in zone)
        line.text = `${names.card(object)} stays in the graveyard`
    }
    const entered = view !== null && typeof view !== 'string' && 'Entered' in view ? view.Entered : null
    if (entered !== null) {
      if (entered.controller === actor)
        line.text = line.text.replace(` under ${names.seat(entered.controller)}'s control`, '')
      // It stands for the move as well, which is news.
      if (arrived.delete(entered.object)) line.minor = false
    }
    const turn = view !== null && typeof view !== 'string' && 'TurnBegan' in view
    const triggered = view !== null && typeof view !== 'string' && 'AbilityTriggered' in view
    if (triggered && trigger !== null && trigger.text === line.text) {
      trigger.count += 1
      const kept = lines[trigger.at]
      if (kept !== undefined) kept.text = triggeredTimes(trigger.text, trigger.count)
      return
    }
    const gone =
      view !== null && typeof view !== 'string' && 'CardDiscarded' in view ? view.CardDiscarded : null
    if (gone !== null) {
      const kept = discard?.player === gone.player && discard.at === lines.length - 1 ? discard : null
      const head = kept === null ? undefined : lines[kept.at]
      if (kept !== null && head !== undefined) {
        kept.cards.push(gone.object)
        head.text = `${names.seat(gone.player)} discards ${joinWords(kept.cards.map(names.card))}`
        return
      }
      discard = { at: lines.length, player: gone.player, cards: [gone.object] }
    }
    // The card drawn is the draw step: it needs no heading, nor do the steps before it in which nothing was said.
    if (draws(event) && lines.at(-1)?.text === STEP_LABEL.Draw)
      while (lines.at(-1)?.kind === 'step') lines.pop()
    if (triggered) trigger = { at: lines.length, text: line.text, count: 1 }
    else if (!line.minor) trigger = null
    const begins = view !== null && typeof view !== 'string' && 'ResolutionBegan' in view
    const said = lineOf(
      seq,
      (turn ? options.heads?.get(seq) : undefined) ?? line.text,
      line.minor,
      turn ? 'turn' : 'play',
    )
    if (begins) {
      const { object } = view.ResolutionBegan
      const under =
        put !== null && put.at === lines.length - 1 && put.id === (names.ability?.(object) ?? object)
      held = under ? said : null
      head = under ? null : lines.length
    }
    // An Aura that resolves is attached to something: that line says both.
    if (
      view !== null &&
      typeof view !== 'string' &&
      'Attached' in view &&
      lines.at(-1)?.text === `${names.card(view.Attached.object)} resolves`
    )
      lines.pop()
    if (!begins || held === null) lines.push(said)
    const from = view === null || typeof view === 'string' ? undefined : putBy(view)
    if (from !== undefined) put = { at: lines.length - 1, id: from }
    if (turn && options.viewer != null && view.TurnBegan.active === options.viewer) {
      const first = log[0]?.seq ?? 0
      const told = options.summaries?.get(seq)
      let since = told?.lines ?? []
      const live = options.live?.turn === view.TurnBegan.number ? options.live.round : undefined
      // Before the first turn of a game and before an extra turn no other seat had one to tell of.
      if (live?.active !== undefined && live.active !== options.viewer) {
        since = roundLines(live, names, options.viewer)
        options.summaries?.set(seq, { first, lines: since })
      } else if (told === undefined || told.first >= first) {
        since = sinceLastTurn(log, index, names, options.viewer)
        options.summaries?.set(seq, { first, lines: since })
      }
      if (since.length > 0) lines.push(lineOf(seq + 0.01, 'Since your last turn', false, 'since'))
      since.forEach((text, place) => lines.push(lineOf(seq + 0.02 + place / 1000, text, false, 'since')))
    }
    if (view !== null && typeof view !== 'string' && 'ResolutionBegan' in view) {
      began = view.ResolutionBegan.object
      stepStart = lines.length
      opened = lines.length
    }
    const byHand = byHandLine(event, names, rulesTold)
    // Half a step after its event: a line of its own that keeps the keys of the lines unique.
    if (byHand !== null) {
      lines.push({ ...lineOf(seq + 0.5, byHand), manual: true })
    }
  })
  flush()
  return foldRepeats(withoutEmptySteps(lines)).map((line) => ({
    ...line,
    text: sentenceCase(speak(line.text)),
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
