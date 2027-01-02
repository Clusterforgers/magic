/** What a player's own turn begins with: the battlefield as their last turn left it, until their first play. Pure. */
import { sharesTurn } from '@/lib/teams'
import type { Event, EventView, ObjectId, ObjectView, PlayerId, StateView } from '@/protocol/generated'
import { NO_ROUND, roundAfter } from './round'
import type { Look, Round } from './round'

type Objects = Readonly<Record<ObjectId, ObjectView>>

/** What a permanent was as the seat's last turn ended: whose and how big. */
export interface Then {
  controller: PlayerId
  /** Power, toughness and loyalty together. */
  size: number
}

/** The table as the page held it; no view before the first state. */
interface Table {
  view: StateView | null
  objects: Objects
  /** The names of cards that are out of sight, by their object. */
  names?: Readonly<Record<ObjectId, string>>
}

/** The battlefield the seat's last turn left. */
export interface SinceTurn {
  then: ReadonlyMap<ObjectId, Then>
  /** The seat's turn runs and it has made no play in it: the news is shown. */
  open: boolean
  /** What the others' turns held since. */
  round: Round
}

/** What happened to a permanent since the seat's last turn. */
export type News = 'New' | 'Grew' | 'Taken'

const loyaltyOf = (object: ObjectView): number =>
  (object.counters ?? []).reduce((sum, [kind, count]) => sum + (kind === 'loyalty' ? count : 0), 0)

const thenOf = (object: ObjectView): Then => ({
  controller: object.controller,
  size: (object.power ?? 0) + (object.toughness ?? 0) + loyaltyOf(object),
})

const isLandAlone = (object: ObjectView): boolean => object.types.length === 1 && object.types[0] === 'Land'

/** The news of `object`, or null: a permanent that changed hands says so first. A land that is nothing else is no news. */
export function newsOf(since: SinceTurn | null, object: ObjectView): News | null {
  if (since?.open !== true || object.zone !== 'Battlefield') return null
  const then = since.then.get(object.id)
  if (then === undefined) return isLandAlone(object) ? null : 'New'
  const now = thenOf(object)
  if (now.controller !== then.controller) return 'Taken'
  return now.size > then.size ? 'Grew' : null
}

/** Whether `seat` played a land, cast, activated or attacked in `events`. */
function plays(events: readonly EventView[], seat: PlayerId): boolean {
  return events.some((view) => {
    if (!('Public' in view) || typeof view.Public === 'string') return false
    const event = view.Public
    if ('LandPlayed' in event) return event.LandPlayed.player === seat
    if ('SpellCast' in event) return event.SpellCast.player === seat
    if ('AbilityActivated' in event) return event.AbilityActivated.player === seat
    return (
      'AttackersDeclared' in event &&
      event.AttackersDeclared.player === seat &&
      event.AttackersDeclared.attackers.length > 0
    )
  })
}

/** Looks cards up in `after`, else in `before`, which still holds what the batch took away. */
function lookIn(before: Table, after: { view: StateView; objects: Objects }): Look {
  const commanders = new Set(
    after.view.players.flatMap((player) => (player.commanders ?? []).map((one) => one.object)),
  )
  return (id) => {
    const then = before.objects[id]
    const now = after.objects[id]
    const name = now?.name || then?.name || before.names?.[id] || ''
    const known = then ?? now
    if (known === undefined) return name === '' ? undefined : { name }
    return {
      name,
      // Where it is now, a card is its owner's again.
      seat: then?.zone === 'Battlefield' ? then.controller : known.owner,
      owner: known.owner,
      land: isLandAlone(known),
      creature: known.types.includes('Creature'),
      commander: commanders.has(id),
    }
  }
}

/** The events of the others' turns in `events`, the last turn of which is the seat's own where `own` says so of `active`. */
function othersIn(
  events: readonly EventView[],
  own: (active: PlayerId) => boolean,
  { left, back }: { left: boolean; back: boolean },
): readonly EventView[] {
  const turns = events.flatMap((one, at) =>
    'Public' in one && typeof one.Public !== 'string' && 'TurnBegan' in one.Public
      ? [{ at, own: own(one.Public.TurnBegan.active) }]
      : [],
  )
  // The seat's own turn is over from the first turn of another on, and begins again with the last of its own.
  const from = left ? (turns.find((turn) => !turn.own)?.at ?? events.length) : 0
  const to = back ? (turns.findLast((turn) => turn.own)?.at ?? events.length) : events.length
  return events.slice(from, to)
}

/**
 * `since` after a batch that led from `before` to `after`: a turn of `seat` that ends leaves its battlefield, the next
 * one opens the news and the seat's first play closes it. `made` are the events of the running turn, where `events` are
 * not one batch.
 */
export function sinceAfter(
  since: SinceTurn | null,
  before: Table,
  after: { view: StateView; objects: Objects },
  events: readonly EventView[],
  seat: PlayerId | null,
  made: readonly EventView[] = events,
): SinceTurn | null {
  if (seat === null || before.view === null) return since
  const { view } = after
  const own = (active: PlayerId): boolean => sharesTurn(view.house_rules?.teams, seat, active)
  const passed = before.view.turn.number !== view.turn.number
  const mine = own(view.turn.active)
  const left = passed && own(before.view.turn.active)
  let next = since
  if (left) {
    const board = Object.values(before.objects).filter((object) => object.zone === 'Battlefield')
    next = {
      then: new Map(board.map((object) => [object.id, thenOf(object)])),
      open: false,
      round: NO_ROUND,
    }
  }
  if (next === null) return null
  const open = mine && (passed || next.open) && !plays(made, seat)
  const heard = mine && !passed ? [] : othersIn(events, own, { left, back: mine })
  const round = roundAfter(next.round, heard, lookIn(before, after))
  return open === next.open && round === next.round ? next : { ...next, open, round }
}

/**
 * The object `event` put onto the battlefield, or undefined. A permanent spell arrives as it resolves, with no change of
 * zone told; an instant that resolves is named too and is never on the battlefield.
 */
function arrivedIn(event: Exclude<Event, string>): ObjectId | undefined {
  if ('TokenCreated' in event) return event.TokenCreated.object
  if ('SpellResolved' in event) return event.SpellResolved.object
  if ('LandPlayed' in event) return event.LandPlayed.object
  if ('Entered' in event) return event.Entered.object
  return 'ZoneChanged' in event && event.ZoneChanged.to === 'Battlefield'
    ? event.ZoneChanged.object
    : undefined
}

/**
 * The news for a page that comes back (a reload, a lost line) and holds none: read from `history`, the latest events of
 * the game, where it reaches back to the last turn of the seat that is over. It knows what came; what grew or changed
 * hands it takes as it stands.
 */
function sinceHistory(
  history: readonly EventView[],
  after: { view: StateView; objects: Objects },
  names: Table['names'],
  seat: PlayerId | null,
): SinceTurn | null {
  if (seat === null) return null
  const { view, objects } = after
  const own = (active: PlayerId): boolean => sharesTurn(view.house_rules?.teams, seat, active)
  const turns = history.flatMap((one, at) =>
    'Public' in one && typeof one.Public !== 'string' && 'TurnBegan' in one.Public
      ? [{ at, own: own(one.Public.TurnBegan.active) }]
      : [],
  )
  const now = turns.at(-1)
  const last = turns.slice(0, -1).findLastIndex((turn) => turn.own)
  if (now === undefined || last < 0) return null
  const from = turns[last + 1]?.at ?? 0
  const made = thisTurn(history)
  const mine = own(view.turn.active)
  const open = mine && !plays(made, seat)
  const came = new Set(
    history
      .slice(from)
      .flatMap((one) => ('Public' in one && typeof one.Public !== 'string' ? [arrivedIn(one.Public)] : [])),
  )
  const board = Object.values(objects).filter(
    (object) => object.zone === 'Battlefield' && !came.has(object.id),
  )
  const look = lookIn({ view: null, objects: {}, names }, after)
  return {
    then: new Map(board.map((object) => [object.id, thenOf(object)])),
    open,
    round: roundAfter(NO_ROUND, history.slice(from, mine ? now.at : undefined), look),
  }
}

/** The events of the turn that runs, of `history`. */
function thisTurn(history: readonly EventView[]): readonly EventView[] {
  return history.slice(
    history.findLastIndex(
      (one) => 'Public' in one && typeof one.Public !== 'string' && 'TurnBegan' in one.Public,
    ) + 1,
  )
}

/**
 * `since` after a snapshot: read from its history for a page that holds none or whose game was rewound. `missed` is how
 * many of its events the page has not seen.
 */
export function sinceSnapshot(
  since: SinceTurn | null,
  before: Table,
  after: { view: StateView; objects: Objects },
  { history, missed, rewound }: { history: readonly EventView[]; missed: number; rewound: boolean },
  seat: PlayerId | null,
): SinceTurn | null {
  const read = since === null || rewound ? sinceHistory(history, after, before.names, seat) : null
  const unseen = history.slice(Math.max(0, history.length - Math.max(0, missed)))
  return read ?? sinceAfter(since, before, after, unseen, seat, thisTurn(history))
}
