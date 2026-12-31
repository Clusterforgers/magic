/** What took a permanent from the battlefield, in the words of the table: "Bo's Doom Blade destroyed it". Read from the log alone. */
import type { LogEntry } from '@/play/store'
import type { Event, ObjectId, PlayerId, ZoneCause } from '@/protocol/generated'
import type { CommanderDestination } from './commander'
import { abilitySources } from './eventContext'
import { joinWords } from './nameWords'
import { speak, VIEWER } from './speech'

/** How to call the seats and cards the sentence names; `holder` is who controls a card, where that is known. */
export interface DownfallNames {
  seat: (seat: PlayerId) => string
  card: (id: ObjectId) => string
  holder: (id: ObjectId) => PlayerId | undefined
}

type Told = Exclude<Event, string>

const told = (entry: LogEntry): Event | null => ('Public' in entry.event ? entry.event.Public : null)

/** Why `event` put `object` into a graveyard or exile; a death by state-based actions comes as an event of its own. */
function left(event: Told, object: ObjectId): ZoneCause | null {
  if ('CreatureDied' in event)
    return event.CreatureDied.object === object ? { StateBased: { Died: event.CreatureDied.cause } } : null
  if (!('ZoneChanged' in event) || event.ZoneChanged.object !== object) return null
  const { to, cause } = event.ZoneChanged
  return to === 'Exile' || (typeof to !== 'string' && 'Graveyard' in to) ? cause : null
}

/** The spell or ability that resolves at the end of `events`, or resolved since the last pass (the log grants priority before it tells what state-based actions do). */
function doing(events: readonly (Event | null)[], ended: boolean): ObjectId | undefined {
  const closed = new Set<ObjectId>()
  for (const event of events.toReversed()) {
    if (event === null || typeof event === 'string') continue
    if ('PriorityPassed' in event) return undefined
    if ('ResolutionEnded' in event && !ended) closed.add(event.ResolutionEnded.object)
    if ('ResolutionBegan' in event && !closed.has(event.ResolutionBegan.object))
      return event.ResolutionBegan.object
  }
  return undefined
}

/** The damage dealt to `object` since the turn began, a sum for each source, and whether deathtouch did it. */
function damageTo(events: readonly (Event | null)[], object: ObjectId): [Map<ObjectId, number>, ObjectId?] {
  const dealt = new Map<ObjectId, number>()
  let touched: ObjectId | undefined
  for (const event of events) {
    if (event === 'DamageCleared') dealt.clear()
    if (event === null || typeof event === 'string' || !('DamageDealt' in event)) continue
    const { source, target, amount, deathtouch } = event.DamageDealt
    if (!('Object' in target) || target.Object !== object) continue
    dealt.set(source, (dealt.get(source) ?? 0) + amount)
    if (deathtouch === true) touched = source
  }
  return [dealt, touched]
}

/**
 * What put `object` into a graveyard or exile, or would put it into `instead`, as one sentence about "it"; null where
 * the log no longer tells. The log says all of it to every seat, so the sentence gives nothing away.
 */
export function downfall(
  log: readonly LogEntry[],
  object: ObjectId,
  instead: CommanderDestination | null,
  names: DownfallNames,
): string | null {
  const events = log.map(told)
  const sources = abilitySources(log.map((entry) => entry.event))
  const casters = new Map<ObjectId, PlayerId>()
  for (const event of events) {
    if (event === null || typeof event === 'string') continue
    if ('SpellCast' in event) casters.set(event.SpellCast.object, event.SpellCast.player)
    if ('AbilityPutOnStack' in event)
      casters.set(event.AbilityPutOnStack.object, event.AbilityPutOnStack.controller)
  }
  const whose = (id: ObjectId): string => {
    const card = sources.get(id) ?? id
    const holder = casters.get(id) ?? names.holder(card)
    return holder === undefined ? names.card(card) : `${names.seat(holder)}'s ${names.card(card)}`
  }
  const say = (text: string | null): string | null => (text === null ? null : speak(text))

  if (instead !== null) {
    const by = doing(events, false)
    if (by === undefined || by === object) return null
    const VERB: Record<CommanderDestination, string> = {
      graveyard: 'takes it',
      exile: 'exiles it',
      hand: 'returns it',
      library: 'takes it',
    }
    return say(`${whose(by)} ${VERB[instead]}.`)
  }

  const at = events.findLastIndex(
    (event) => event !== null && typeof event !== 'string' && left(event, object) !== null,
  )
  const move = events[at]
  if (move === undefined || move === null || typeof move === 'string') return null
  const cause = left(move, object)
  const before = events.slice(0, at)
  if (cause === null) return null
  if (typeof cause === 'object') {
    if (!('StateBased' in cause)) {
      const by = doing(before, false)
      return say(by === undefined ? null : `${whose(by)} exiled it.`)
    }
    const rule = cause.StateBased
    if (rule === 'LegendRule') return 'You kept another with the same name.'
    if (typeof rule === 'string') return null
    const [dealt, touched] = damageTo(before, object)
    const by = doing(before, true)
    // Damage in the form of -1/-1 counters is told as damage.
    if (rule.Died === 'ZeroToughness' && (by !== undefined || dealt.size === 0)) {
      return say(by === undefined ? 'Its toughness fell to 0.' : `${whose(by)} took its toughness to 0.`)
    }
    if (rule.Died === 'Deathtouch' && touched !== undefined)
      return say(`It died to deathtouch from ${whose(touched)}.`)
    if (dealt.size === 0) return null
    const total = [...dealt.values()].reduce((sum, amount) => sum + amount, 0)
    const [most, ...rest] = [...dealt.entries()]
      .toSorted((a, b) => b[1] - a[1])
      .map(([source]) => whose(source))
    const said = rest.length <= 1 ? [most, ...rest] : [most, `${rest.length} others`]
    return say(`It died to ${total} damage from ${joinWords(said.filter((one) => one !== undefined))}.`)
  }
  const by = doing(before, false)
  if (by === object) return null
  if (cause === 'Sacrificed')
    return say(by === undefined ? 'It was sacrificed.' : `It was sacrificed to ${whose(by)}.`)
  if (by === undefined) return cause === 'Destroyed' || cause === 'Buried' ? 'It was destroyed.' : null
  const DID: Partial<Record<Extract<ZoneCause, string>, string>> = {
    Destroyed: 'destroyed it',
    Buried: 'destroyed it',
    Exiled: 'exiled it',
    Countered: 'countered it',
    Milled: 'milled it',
    Discarded: 'made you discard it',
    Moved: 'put it there',
  }
  const did = DID[cause]
  if (did === undefined || (cause === 'Discarded' && names.seat(casters.get(by) ?? -1) === VIEWER))
    return null
  return say(`${whose(by)} ${did}.`)
}
