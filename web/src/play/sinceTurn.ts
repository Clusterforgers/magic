/** What a player's own turn begins with: the battlefield as their last turn left it, until their first play. Pure. */
import { sharesTurn } from '@/lib/teams'
import type { Event, EventView, ObjectId, ObjectView, PlayerId, StateView } from '@/protocol/generated'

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
}

/** The battlefield the seat's last turn left. */
export interface SinceTurn {
  then: ReadonlyMap<ObjectId, Then>
  /** The seat's turn runs and it has made no play in it: the news is shown. */
  open: boolean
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

/**
 * `since` after a batch that led from `before` to `after`: a turn of `seat` that ends leaves its battlefield, the next
 * one opens the news and the seat's first play closes it.
 */
export function sinceAfter(
  since: SinceTurn | null,
  before: Table,
  after: StateView,
  events: readonly EventView[],
  seat: PlayerId | null,
): SinceTurn | null {
  if (seat === null || before.view === null) return since
  const own = (view: StateView): boolean => sharesTurn(view.house_rules?.teams, seat, view.turn.active)
  const passed = before.view.turn.number !== after.turn.number
  let next = since
  if (passed && own(before.view)) {
    const board = Object.values(before.objects).filter((object) => object.zone === 'Battlefield')
    next = { then: new Map(board.map((object) => [object.id, thenOf(object)])), open: false }
  }
  if (next === null) return null
  const open = own(after) && (passed || next.open) && !plays(events, seat)
  return open === next.open ? next : { ...next, open }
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
 * The news for a page that comes back in `seat`'s own turn (a reload, a lost line) and holds none: read from `history`,
 * the latest events of the game, where it reaches back to the turn of the seat before this one. It knows what came; what
 * grew or changed hands it takes as it stands.
 */
function sinceHistory(
  history: readonly EventView[],
  view: StateView,
  objects: Objects,
  seat: PlayerId | null,
): SinceTurn | null {
  if (seat === null || !sharesTurn(view.house_rules?.teams, seat, view.turn.active)) return null
  const events = history.flatMap((one) =>
    'Public' in one && typeof one.Public !== 'string' ? [one.Public] : [],
  )
  const turns = events.flatMap((event, at) =>
    'TurnBegan' in event
      ? [{ at, own: sharesTurn(view.house_rules?.teams, seat, event.TurnBegan.active) }]
      : [],
  )
  const now = turns.at(-1)
  const last = turns.slice(0, -1).findLastIndex((turn) => turn.own)
  if (now === undefined || last < 0) return null
  const from = turns[last + 1]?.at ?? 0
  const came = new Set(events.slice(from).map(arrivedIn))
  const board = Object.values(objects).filter(
    (object) => object.zone === 'Battlefield' && !came.has(object.id),
  )
  const made = events.slice(now.at).map((event): EventView => ({ Public: event }))
  return {
    then: new Map(board.map((object) => [object.id, thenOf(object)])),
    open: !plays(made, seat),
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

/** `since` after a snapshot: read from its history for a page that holds none or whose game was rewound. */
export function sinceSnapshot(
  since: SinceTurn | null,
  before: Table,
  after: { view: StateView; objects: Objects },
  { history, rewound }: { history: readonly EventView[]; rewound: boolean },
  seat: PlayerId | null,
): SinceTurn | null {
  const read = since === null || rewound ? sinceHistory(history, after.view, after.objects, seat) : null
  return read ?? sinceAfter(since, before, after.view, thisTurn(history), seat)
}
