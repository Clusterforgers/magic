/** What the others did since a seat's last turn, gathered event by event, so a round longer than the log is still told whole. Pure; public events only. */
import type { Event, EventView, LossReason, ObjectId, PlayerId, Zone } from '@/protocol/generated'

/** What the page knew of a card while it was in sight. */
export interface Seen {
  name: string
  /** Who controls it, else who owns it; undefined where nobody knows any more. */
  seat?: PlayerId | undefined
  owner?: PlayerId | undefined
  land?: boolean
  creature?: boolean
  commander?: boolean
}

/** Looks a card up as the events name it. */
export type Look = (id: ObjectId) => Seen | undefined

/** What something happened of: a spell, the source of an ability, or the attack of `seat` where no card is named. */
export interface Why {
  seat: PlayerId | undefined
  card: string | null
}

/** A permanent that left the battlefield. */
export interface Gone extends Seen {
  id: ObjectId
  why: Why | null
  to: 'hand' | 'sacrificed' | 'away'
}

/** What a round held so far. */
export interface Round {
  /** Whose turn runs. */
  active: PlayerId | undefined
  /** What resolves right now. */
  resolving: Why | null
  /** What resolved last in this step, or the attack whose damage is dealt: a creature dies of it a moment later. */
  last: Why | null
  /** The spells and abilities that went on the stack, by their object. */
  stack: Readonly<Record<ObjectId, Why>>
  casts: readonly { seat: PlayerId; id: ObjectId; card: string }[]
  attacks: readonly { seat: PlayerId; id: ObjectId; card: string; at: PlayerId }[]
  gone: readonly Gone[]
  /** Life won and lost, apart from life paid: a player's own choice is no news to them. */
  life: readonly { seat: PlayerId; amount: number; why: Why | null }[]
  milled: readonly PlayerId[]
  out: readonly { seat: PlayerId; reason: LossReason }[]
}

/** A round in which nothing has happened. */
export const NO_ROUND: Round = {
  active: undefined,
  resolving: null,
  last: null,
  stack: {},
  casts: [],
  attacks: [],
  gone: [],
  life: [],
  milled: [],
  out: [],
}

const isHand = (zone: Zone): boolean => typeof zone === 'object' && 'Hand' in zone

/** The seat whose hand, library, graveyard or command zone `zone` is. */
const seatOf = (zone: Zone): PlayerId | undefined =>
  typeof zone === 'string' ? undefined : Object.values(zone)[0]

/** The permanent `event` put onto the battlefield, or undefined. */
function arrived(event: Exclude<Event, string>): ObjectId | undefined {
  if ('Entered' in event) return event.Entered.object
  return 'ZoneChanged' in event && event.ZoneChanged.to === 'Battlefield'
    ? event.ZoneChanged.object
    : undefined
}

function step(round: Round, event: Exclude<Event, string>, look: Look): Round {
  const back = arrived(event)
  // Exiled and returned is not gone: it stands there again.
  if (back !== undefined)
    return round.gone.some((one) => one.id === back)
      ? { ...round, gone: round.gone.filter((one) => one.id !== back) }
      : round
  const name = (id: ObjectId): string => look(id)?.name || 'a card'
  const leaves = (id: ObjectId, to: Gone['to'], why: Why | null, owner?: PlayerId): Round => {
    const seen = look(id)
    const seat = seen?.seat ?? owner
    const one: Gone = { ...seen, name: name(id), id, seat, owner: owner ?? seen?.owner ?? seat, to, why }
    return { ...round, gone: [...round.gone, one] }
  }
  if ('TurnBegan' in event) return { ...round, active: event.TurnBegan.active, resolving: null, last: null }
  if ('StepBegan' in event) {
    const combat = ['CombatDamage', 'FirstStrikeDamage'].includes(event.StepBegan.step)
    return { ...round, resolving: null, last: combat ? { seat: round.active, card: null } : null }
  }
  if ('SpellCast' in event) {
    const { player: seat, object: id } = event.SpellCast
    const card = name(id)
    return {
      ...round,
      stack: { ...round.stack, [id]: { seat, card } },
      casts: [...round.casts, { seat, id, card }],
    }
  }
  if ('AbilityPutOnStack' in event) {
    const { object, source, controller: seat } = event.AbilityPutOnStack
    return { ...round, stack: { ...round.stack, [object]: { seat, card: name(source.id) } } }
  }
  if ('ResolutionBegan' in event) {
    const { object } = event.ResolutionBegan
    const why = round.stack[object] ?? { seat: look(object)?.seat, card: name(object) }
    return { ...round, resolving: why, last: why }
  }
  if ('ResolutionEnded' in event) return { ...round, resolving: null }
  if ('AttackersDeclared' in event) {
    const { player: seat, attackers } = event.AttackersDeclared
    const more = attackers.flatMap(([id, target]) =>
      'Player' in target ? [{ seat, id, card: name(id), at: target.Player }] : [],
    )
    // Who attacks has the turn, also where the events do not reach back to its beginning.
    return { ...round, active: seat, attacks: [...round.attacks, ...more] }
  }
  if ('PlayerLost' in event) {
    const { player: seat, reason } = event.PlayerLost
    return { ...round, out: [...round.out, { seat, reason }] }
  }
  const costs = (seat: PlayerId, amount: number): Round => ({
    ...round,
    life: [...round.life, { seat, amount, why: round.resolving ?? round.last }],
  })
  if ('DamageDealt' in event) {
    const { target, amount, form } = event.DamageDealt
    if (!('Player' in target) || form === 'Infect' || form === 'NoLifeLoss') return round
    return costs(target.Player, -(typeof form === 'object' ? amount * form.LossTimes : amount))
  }
  if ('LifeLost' in event) return costs(event.LifeLost.player, -event.LifeLost.amount)
  if ('LifeGained' in event) return costs(event.LifeGained.player, event.LifeGained.amount)
  if ('CreatureDied' in event) return leaves(event.CreatureDied.object, 'away', round.resolving ?? round.last)
  if (!('ZoneChanged' in event)) return round
  const { object, from, to, cause } = event.ZoneChanged
  if (cause === 'Milled') {
    const seat = seatOf(to) ?? seatOf(from)
    return seat === undefined ? round : { ...round, milled: [...round.milled, seat] }
  }
  if (from !== 'Battlefield' || to === 'PhasedOut') return round
  const how = isHand(to) ? 'hand' : cause === 'Sacrificed' ? 'sacrificed' : 'away'
  // What is sacrificed outside a resolution pays for something: nothing took it away.
  const why = round.resolving ?? (how === 'sacrificed' ? null : round.last)
  return leaves(object, how, why, seatOf(to))
}

/** `round` with `events` added, whose cards `look` names. */
export function roundAfter(round: Round, events: readonly EventView[], look: Look): Round {
  return events.reduce(
    (now, view) => ('Public' in view && typeof view.Public !== 'string' ? step(now, view.Public, look) : now),
    round,
  )
}
