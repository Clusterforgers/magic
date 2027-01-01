/**
 * The turn feed: what one batch tells the turn cues (the banner, the ticker and the ladder), worked out from the game
 * before the batch, the game after it and the batch's events alone. It reads nothing a seat does not already see on
 * its own screen and never says how another seat passed: a step counts as skipped when it began and ended inside one
 * batch, which the server makes the same for every seat (`docs/ui-design.md`, Priority, stops and information leaks), and the only reason
 * it gives is for the viewer's own main phase.
 */
import { hostsBefore } from '@/play/hosts'
import type { HostRef } from '@/play/hosts'
import type { PlayState } from '@/play/store'
import type {
  Event,
  EventView,
  HiddenEvent,
  ObjectView,
  PlayerId,
  PlayerView,
  Step,
} from '@/protocol/generated'
import { commanderDamageLine } from '../commander'
import { commanderHits } from '../commanderLog'
import { eventContexts } from '../eventContext'
import { describeEvent } from '../eventText'
import { fighterOf } from '../fighter'
import { speak, voiced } from '../speech'
import type { EventNames } from '../eventText'
import { batchBetween } from '../fx/batch'
import type { Moment } from '../fx/derive'
import { sinceLastTurn } from '../sinceTurn'
import { turnParty, turnTeammate } from '../selectors'
import { STEP_LABEL, whoseTurn } from '../turnText'
import { TICKER_MAX_LINES } from './timing'

/** Turns a seat number into the name the cues show. */
export type SeatNames = (seat: PlayerId) => string

/** What a ticker line is: what a seat did since the viewer's last turn, a note on skipped steps, the reason for the viewer's own skip, or the newest event. */
export type TickerKind = 'since' | 'skipped' | 'reason' | 'event'

/** One line of the ticker. */
export interface TickerLine {
  kind: TickerKind
  text: string
  /** The same in fewer words, for a line with too little room. */
  short?: readonly string[]
}

/** The words of the turn banner: whose turn has begun and which round it is. */
export interface BannerCue {
  /** The viewer's own turn. */
  yours: boolean
  /** "Your turn" or "Bo's turn". */
  who: string
  /** The turn number, from 1. */
  turn: number
  /** The round, from 1. */
  round: number
}

/** What one batch means for the turn cues. */
export interface Feed {
  /** Set when the turn number or the active seat changed over the batch. */
  banner: BannerCue | null
  /** The ticker lines of the batch, in the order they show, at most `TICKER_MAX_LINES`. */
  lines: readonly TickerLine[]
  /** The steps of the turn the batch ends in that went by without a window, in turn order, for the ladder. */
  skipped: readonly Step[]
  /** The sentence a polite live region says for the banner; empty when there is no banner. */
  announcement: string
}

/** Settings that depend on the viewer's own session rather than the batch. */
export interface FeedOptions {
  /** The viewer was passing on its own request (a yield), which explains its passes better than the table does. */
  yielding?: boolean
  /** The viewer skips stops with nothing new to do, so its second main phase may pass though it had plays. */
  skipsIdle?: boolean
  /** A replay: the banner names every turn in the third person, whatever seat the replay is seen from. */
  replay?: boolean
  /** What the others did since the viewer's last turn (`sinceLastTurn`), when the batch begins a turn of the viewer. */
  since?: readonly string[]
}

/** The most step names a skip note lists before it counts the rest. */
const NOTE_NAMES = 3

/** "Skipped Upkeep, Draw", or "Skipped Upkeep, Draw, Precombat main and 4 more" for a long run. */
export function skipNote(steps: readonly Step[]): string {
  const names = [...new Set(steps.map((step) => STEP_LABEL[step]))]
  if (names.length <= NOTE_NAMES) return `Skipped ${names.join(', ')}`
  return `Skipped ${names.slice(0, NOTE_NAMES).join(', ')} and ${names.length - NOTE_NAMES} more`
}

/** The note for ever less room: fewer names and how many more ("Skipped End step and 2 more"), then "Skipped 3 steps". */
export function skipShorter(steps: readonly Step[]): string[] {
  const names = [...new Set(steps.map((step) => STEP_LABEL[step]))]
  const forms: string[] = []
  for (let kept = Math.min(names.length, NOTE_NAMES + 1) - 1; kept > 0; kept -= 1)
    if (names.length <= NOTE_NAMES || kept < NOTE_NAMES)
      forms.push(`Skipped ${names.slice(0, kept).join(', ')} and ${names.length - kept} more`)
  return [...forms, names.length === 1 ? 'Skipped a step' : `Skipped ${names.length} steps`]
}

/** The sentences that explain a skip, and only the viewer's own: the game passed its main phase for it. */
export const OWN_REASON = 'You had no plays'
/** The same where the viewer skips its idle stops: a hand may have been full of plays, but of none that were new. */
export const IDLE_REASON = 'Nothing new since your first main phase'

interface Run {
  step: Step
  /** Somebody was given priority in the step, so it had a window that nobody was asked about. */
  granted: boolean
  /** Something happened in the step that the table shows, so it did not go by unseen. */
  busy: boolean
  /** The viewer is the active seat of the turn the step belongs to. */
  own: boolean
  /** How many turns had begun in the batch before the step did. */
  turns: number
}

/** What makes a step more than a window that went by: "Skipped Combat damage" after damage would deny it. */
const HAPPENS = ['DamageDealt', 'SpellCast', 'AbilityActivated', 'AbilityTriggered', 'SpellResolved'] as const

// The steps begun in the batch, in order. Untap and cleanup never grant priority, so they never count as skipped.
function runsIn(events: readonly EventView[], viewer: PlayerId, active: PlayerId): Run[] {
  const runs: Run[] = []
  let turns = 0
  let seatActive = active
  for (const view of events) {
    if (!('Public' in view) || typeof view.Public === 'string') continue
    const event = view.Public
    if ('TurnBegan' in event) {
      seatActive = event.TurnBegan.active
      turns += 1
    } else if ('StepBegan' in event) {
      runs.push({
        step: event.StepBegan.step,
        granted: false,
        busy: false,
        own: seatActive === viewer,
        turns,
      })
    } else if ('PriorityGranted' in event) {
      const last = runs.at(-1)
      if (last !== undefined) last.granted = true
    } else if (HAPPENS.some((kind) => kind in event)) {
      const last = runs.at(-1)
      if (last !== undefined) last.busy = true
    }
  }
  return runs
}

// What a seat is told of an event that moves a card in secret, without the card: its draw, and a move into a hand or library.
function withoutCard(event: Event): HiddenEvent | null {
  if (typeof event === 'string') return null
  if ('CardDrawn' in event) return { CardDrawn: { player: event.CardDrawn.player } }
  if ('ZoneChanged' in event) {
    const { from, to, cause } = event.ZoneChanged
    const inSecret = typeof to !== 'string' && ('Hand' in to || 'Library' in to)
    return inSecret ? { ZoneChanged: { from, to, cause } } : null
  }
  return null
}

// A viewer is shown its own draw as a draw, never as the card, so the line is the one every other seat reads.
function sameForEverySeat(view: EventView): EventView {
  if (!('Public' in view)) return view
  const hidden = withoutCard(view.Public)
  return hidden === null ? view : { Hidden: hidden }
}

const startsTurn = (view: EventView): boolean =>
  'Public' in view && typeof view.Public !== 'string' && 'TurnBegan' in view.Public

// Another player who attacked or blocked with nothing: the log says it quietly, and no arrow or damage shows it. The
// viewer's own is no news, and would read as a choice where nothing could attack or block.
function stoodBack(view: EventView, viewer: PlayerId | null): boolean {
  if (!('Public' in view) || typeof view.Public === 'string') return false
  const event = view.Public
  return (
    ('AttackersDeclared' in event &&
      event.AttackersDeclared.attackers.length === 0 &&
      event.AttackersDeclared.player !== viewer) ||
    ('BlockersDeclared' in event &&
      event.BlockersDeclared.blocks.length === 0 &&
      event.BlockersDeclared.player !== viewer)
  )
}

// The newest event line worth reading, else that somebody did not attack or block; the start of a turn is the banner's to tell.
function newestLine(
  events: readonly EventView[],
  names: EventNames,
  banner: boolean,
  players: readonly PlayerView[],
  hosts: readonly (HostRef | null | undefined)[],
  viewer: PlayerId | null,
): TickerLine | null {
  const hits = commanderHits(events, players)
  const contexts = eventContexts(events)
  let still: TickerLine | null = null
  for (let index = events.length - 1; index >= 0; index -= 1) {
    const view = events[index]
    if (view === undefined) continue
    const hit = hits.get(index)
    if (hit !== undefined) {
      const text = commanderDamageLine(
        names.card(hit.source),
        hit.amount,
        names.seat(hit.player),
        hit.total,
        hit.lethal,
      )
      return { kind: 'event', text }
    }
    const line = describeEvent(sameForEverySeat(view), names, contexts[index], hosts[index])
    if (line.minor) {
      // In the past tense: beside "Waiting for Di", "Di doesn't block" reads as a forecast.
      if (stoodBack(view, viewer))
        still ??= { kind: 'event', text: line.text.replace(/\bdo(es)?n't\b/u, "didn't") }
      continue
    }
    return banner && startsTurn(view) ? null : { kind: 'event', text: line.text }
  }
  return still
}

/**
 * What the batch that took the game from `before` to `after` means for the turn cues. Pure: the same game and events
 * give the same feed, and nothing else (no clock, no arrival time, no decision) goes in.
 */
export function deriveFeed(
  before: Moment,
  after: Moment,
  events: readonly EventView[],
  names: SeatNames,
  options: FeedOptions = {},
): Feed {
  const { viewer, stage, result } = after.view
  const was = before.view.turn
  const now = after.view.turn

  const changed = was.number !== now.number || was.active !== now.active
  const left = now.active_left === true
  const { who, yours: shared } = whoseTurn(
    { active: now.active, teammate: turnTeammate(after), party: turnParty(after) },
    options.replay === true ? null : viewer,
    names,
  )
  const yours = shared && !left
  const banner: BannerCue | null =
    changed && stage === 'Turns' && result === null
      ? {
          yours,
          who: left ? `${names(now.active)} left` : who,
          turn: now.number,
          round: now.round,
        }
      : null

  const runs = runsIn(events, viewer, was.active)
  // The last step begun is the one the batch ends in; every step before it began and ended inside the batch.
  const ended = runs.slice(0, -1).filter((run) => run.granted && !run.busy)
  const turnsBegun = runs.at(-1)?.turns ?? 0
  const skipped = ended.filter((run) => run.turns === turnsBegun).map((run) => run.step)

  const went = ended.map((run) => run.step)
  const note = went.length === 0 ? null : skipNote(went)
  const idle = options.skipsIdle === true && !ended.some((run) => run.own && run.step === 'Main1')
  const explained =
    options.yielding !== true &&
    ended.some((run) => run.own && (run.step === 'Main1' || run.step === 'Main2'))
  const eventNames: EventNames = {
    seat: voiced(names, after.view.spectator === true ? null : viewer),
    card: (id) => after.objectsById[id]?.name ?? before.objectsById[id]?.name ?? 'a card',
    fighter: fighterOf(
      after.view.house_rules?.teams,
      (id) => after.objectsById[id] ?? before.objectsById[id],
    ),
    fall: (seat) => after.view.players.find((player) => player.seat === seat)?.fall,
  }
  const hosts = hostsBefore(events, before.objectsById)
  const newest = newestLine(events, eventNames, banner !== null, after.view.players, hosts, viewer)
  const since = banner?.yours === true ? (options.since ?? []) : []
  const lines = [
    ...since.map((text): TickerLine => ({ kind: 'since', text: `Earlier · ${text}` })),
    // What happened, then what passed without anything happening.
    ...(newest === null ? [] : [{ ...newest, text: speak(newest.text) }]),
    ...(note === null
      ? []
      : [{ kind: 'skipped', text: note, short: skipShorter(went) } satisfies TickerLine]),
    ...(explained ? [{ kind: 'reason', text: idle ? IDLE_REASON : OWN_REASON } satisfies TickerLine] : []),
  ].slice(0, TICKER_MAX_LINES)

  const announcement =
    banner === null
      ? ''
      : `${banner.who}, round ${banner.round}, turn ${banner.turn}${note === null ? '' : `. ${note}`}`
  return { banner, lines, skipped, announcement }
}

/** What the others did since the viewer's last turn, when the newest turn of the log is the viewer's own. */
function sinceOf(prev: PlayState, next: PlayState, names: SeatNames): string[] {
  const { view, log } = next
  if (view === null || view.turn.active !== view.viewer) return []
  const at = log.findLastIndex(
    ({ event }) => 'Public' in event && typeof event.Public !== 'string' && 'TurnBegan' in event.Public,
  )
  // Only the batch that began the turn tells it.
  if (at < 0 || (log[at]?.seq ?? 0) <= (prev.log.at(-1)?.seq ?? -1)) return []
  const known = (id: number): ObjectView | undefined => next.objectsById[id] ?? prev.objectsById[id]
  return sinceLastTurn(
    log,
    at,
    {
      seat: voiced(names, view.viewer),
      card: (id) => known(id)?.name || next.logNames[id] || 'a card',
      owner: (id) => known(id)?.owner,
      fall: (seat) => view.players.find((player) => player.seat === seat)?.fall,
    },
    view.viewer,
  ).map(speak)
}

const isEmpty = (feed: Feed): boolean =>
  feed.banner === null && feed.lines.length === 0 && feed.skipped.length === 0

// Each of the cues asks about the same batch, so the answer is kept for the state it was worked out for.
const worked = new WeakMap<PlayState, { prev: PlayState; replay: boolean; feed: Feed | null }>()

/**
 * The feed of the change from `prev` to `next`, or null when it was not a batch (a snapshot, a decision, a chat line)
 * or the batch means nothing to the cues. `replay` names every turn in the third person (`FeedOptions.replay`), as every
 * spectator reads it.
 */
export function feedBetween(
  prev: PlayState,
  next: PlayState,
  names: SeatNames,
  watched = false,
): Feed | null {
  const replay = watched || next.view?.spectator === true
  const hit = worked.get(next)
  if (hit !== undefined && hit.prev === prev && hit.replay === replay) return hit.feed
  const step = batchBetween(prev, next)
  let feed: Feed | null = null
  if (step !== null) {
    const derived = deriveFeed(step.before, step.after, step.events, names, {
      since: replay ? [] : sinceOf(prev, next, names),
      yielding: prev.yielding !== null || next.yielding !== null,
      skipsIdle: next.autoChoices.skip_idle === true,
      replay,
    })
    feed = isEmpty(derived) ? null : derived
  }
  worked.set(next, { prev, replay, feed })
  return feed
}
