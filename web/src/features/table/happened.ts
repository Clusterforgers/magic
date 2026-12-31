/** What cost the viewer life or a permanent since they last chose, and by what: a phone's strip has no room to say it. */
import type { LogEntry } from '@/play/store'
import type { Event, ObjectId, PlayerId, Zone } from '@/protocol/generated'
import { abilitySources, eventContexts } from './eventContext'
import { countedNames } from './eventText'
import { possessive } from './prompt/targetText'

/** What the words need to know of the table. */
export interface HappenedNames {
  /** The viewer's seat. */
  viewer: PlayerId
  /** Whether the life of `seat` is the viewer's too: their own, or their team's in Two-Headed Giant. */
  sharesLife: (seat: PlayerId) => boolean
  seat: (seat: PlayerId) => string
  card: (id: ObjectId) => string
  /** Who owns a card, while the page knows it. */
  owner: (id: ObjectId) => PlayerId | undefined
  /** Who controls a card, while the page knows it. */
  controller: (id: ObjectId) => PlayerId | undefined
}

/** What one cause cost. */
interface Cost {
  life: number
  /** The sources of combat damage, for a cause that names none itself. */
  by: ObjectId[]
  lost: ObjectId[]
  /** The viewer's cards that are in their hand again. */
  back: ObjectId[]
}

/** The most different names one cause lists; the rest is counted. */
const NAMED = 3

/** Combat damage, a cause of its own beside the spells and abilities. */
const COMBAT = 'combat'

const told = ({ event }: LogEntry): Exclude<Event, string> | null =>
  'Public' in event && typeof event.Public !== 'string' ? event.Public : null

const isHand = (zone: Zone): boolean => typeof zone === 'object' && 'Hand' in zone

/** Who owns what `entry` moved: the seat of the hand, library or graveyard it went to, or whom the log remembers. */
function ownerOf(
  { owners }: LogEntry,
  object: ObjectId,
  to: Zone,
  names: HappenedNames,
): PlayerId | undefined {
  const [seat] = typeof to === 'string' ? [] : Object.values(to)
  return typeof seat === 'number' ? seat : (owners?.[object] ?? names.owner(object))
}

/** "Goblin ×2, Zada and 3 more". */
function some(ids: readonly ObjectId[], names: HappenedNames): string {
  const all = ids.map(names.card)
  const kinds = [...new Set(all)]
  if (kinds.length <= NAMED) return countedNames(all)
  const shown = all.filter((name) => kinds.indexOf(name) < NAMED)
  return `${countedNames(shown, ', ')} and ${all.length - shown.length} more`
}

/**
 * One sentence for each source after the log line `after`, the newest first: "Cy's Goblin Trashmaster: you lost Arcane
 * Signet." It tells public events only. What the viewer's own spells and abilities cost and what paid for them is no
 * news and stays out, and so is a permanent that is back on the battlefield.
 */
export function happenedSince(log: readonly LogEntry[], after: number, names: HappenedNames): string[] {
  const from = log.findIndex((entry) => entry.seq > after)
  if (from < 0) return []
  const views = log.map((entry) => entry.event)
  const contexts = eventContexts(views)
  const sources = abilitySources(views)
  const controllers = new Map<ObjectId, PlayerId>()
  const costs = new Map<ObjectId | typeof COMBAT, Cost>()
  // What a creature with no toughness left or lethal damage dies of: the last thing that resolved, or combat.
  let last: ObjectId | typeof COMBAT | null = null
  const costOf = (cause: ObjectId | typeof COMBAT): Cost => {
    const known = costs.get(cause) ?? { life: 0, by: [], lost: [], back: [] }
    costs.set(cause, known)
    return known
  }
  log.forEach((entry, index) => {
    const event = told(entry)
    if (event === null) return
    if ('SpellCast' in event) controllers.set(event.SpellCast.object, event.SpellCast.player)
    if ('AbilityPutOnStack' in event)
      controllers.set(event.AbilityPutOnStack.object, event.AbilityPutOnStack.controller)
    if ('ResolutionBegan' in event) last = event.ResolutionBegan.object
    if ('StepBegan' in event)
      last = ['CombatDamage', 'FirstStrikeDamage'].includes(event.StepBegan.step) ? COMBAT : null
    if (index < from) return
    const cause = contexts[index]?.resolving ?? last
    if ('ZoneChanged' in event && event.ZoneChanged.to === 'Battlefield')
      for (const cost of costs.values()) {
        cost.lost = cost.lost.filter((id) => id !== event.ZoneChanged.object)
        cost.back = cost.back.filter((id) => id !== event.ZoneChanged.object)
      }
    if (cause === null) return
    if ('DamageDealt' in event) {
      const { source, target, amount, form } = event.DamageDealt
      if (!('Player' in target) || !names.sharesLife(target.Player)) return
      if (form === 'Infect' || form === 'NoLifeLoss') return
      const cost = costOf(cause)
      cost.life -= typeof form === 'object' ? amount * form.LossTimes : amount
      if (cause === COMBAT) cost.by.push(source)
    }
    if ('LifeLost' in event && names.sharesLife(event.LifeLost.player))
      costOf(cause).life -= event.LifeLost.amount
    if ('LifeGained' in event && names.sharesLife(event.LifeGained.player))
      costOf(cause).life += event.LifeGained.amount
    if ('ZoneChanged' in event && event.ZoneChanged.from === 'Battlefield')
      if (ownerOf(entry, event.ZoneChanged.object, event.ZoneChanged.to, names) === names.viewer)
        costOf(cause)[isHand(event.ZoneChanged.to) ? 'back' : 'lost'].push(event.ZoneChanged.object)
    // A death by lethal damage or no toughness has an event of its own and no change of zone.
    if ('CreatureDied' in event) {
      const { object } = event.CreatureDied
      if (ownerOf(entry, object, 'Battlefield', names) === names.viewer) costOf(cause).lost.push(object)
    }
  })
  // One permanent that costs a life three times is told once, at the place of the newest.
  const sums = new Map<string, Cost>()
  for (const [cause, cost] of [...costs].reverse()) {
    const card = cause === COMBAT ? undefined : (sources.get(cause) ?? cause)
    const whose = cause === COMBAT ? undefined : (controllers.get(cause) ?? names.controller(card ?? cause))
    if (whose === names.viewer) continue
    const what = card === undefined ? 'Combat' : names.card(card)
    const who = whose === undefined ? what : `${possessive(names.seat(whose))} ${what}`
    const sum = sums.get(who)
    if (sum === undefined) sums.set(who, cost)
    else {
      sum.life += cost.life
      sum.lost.push(...cost.lost)
      sum.back.push(...cost.back)
    }
  }
  return [...sums].flatMap(([who, { life, by, lost, back }]) => {
    if (life >= 0 && lost.length === 0 && back.length === 0) return []
    const did = [
      ...(life < 0 ? [`−${-life} life${by.length === 0 ? '' : ` by ${some(by, names)}`}`] : []),
      ...(lost.length === 0 ? [] : [`you lost ${some(lost, names)}`]),
      ...(back.length === 0 ? [] : [`${some(back, names)} back in your hand`]),
    ]
    return [`${who}: ${did.join(', ')}.`]
  })
}
