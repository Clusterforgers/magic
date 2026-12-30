/** What the others did since the viewer's last turn, in a line for each of them and one for the viewer's losses. */
import type { LogEntry } from '@/play/store'
import { describeLoss } from '@/features/game/outcome'
import type { Event, LossReason, ObjectId, PlayerId, Zone } from '@/protocol/generated'
import { countedNames } from './eventText'
import type { EventNames } from './eventText'

type Damage = Extract<Event, { DamageDealt: unknown }>['DamageDealt']

/** The most different names one line says; the rest is a number. */
const NAMES_MOST = 4

/** What one seat did. */
interface Deeds {
  cast: ObjectId[]
  /** The creatures it attacked the viewer with. */
  attacked: ObjectId[]
  out: LossReason | null
}

/** The public event of an entry, when it has fields. */
const told = (entry: LogEntry | undefined): Exclude<Event, string> | null =>
  entry !== undefined && 'Public' in entry.event && typeof entry.event.Public !== 'string'
    ? entry.event.Public
    : null

/** The names of `ids`, equal ones counted: "Goblin ×15, Krenko and 3 more". */
function namesOf(ids: readonly ObjectId[], names: EventNames): string {
  const all = ids.map((id) => names.card(id))
  const kinds = [...new Set(all)]
  if (kinds.length <= NAMES_MOST) return countedNames(all)
  const shown = all.filter((name) => kinds.indexOf(name) < NAMES_MOST - 1)
  return `${countedNames(shown, ', ')} and ${all.length - shown.length} more`
}

/** Whether a permanent went to a hand, from which it can be cast again: it is not lost. */
const inHand = (to: Zone): boolean => typeof to === 'object' && 'Hand' in to

/** The life `player` loses to `damage`, which no line of its own tells; none where the source gives poison instead. */
function lifeOf({ target, amount, form }: Damage, player: PlayerId): number {
  if (!('Player' in target) || target.Player !== player) return 0
  if (form === 'Infect' || form === 'NoLifeLoss') return 0
  return typeof form === 'object' ? amount * form.LossTimes : amount
}

/**
 * The summary for the turn of `viewer` that begins at `at` in `log`: what each other seat cast and attacked the viewer
 * with, who is out, and what the viewer lost, since the viewer's turn before it. It tells public events only. Empty
 * before the viewer's second turn, unless the log no longer reaches back to the first, and in an extra turn.
 */
export function sinceLastTurn(
  log: readonly LogEntry[],
  at: number,
  names: EventNames,
  viewer: PlayerId,
): string[] {
  let from = at - 1
  for (; from >= 0; from -= 1) {
    const event = told(log[from])
    if (event !== null && 'TurnBegan' in event && event.TurnBegan.active === viewer) break
  }
  if (from < 0 && (log[0]?.seq ?? 0) === 0) return []
  const seats = new Map<PlayerId, Deeds>()
  const deedsOf = (seat: PlayerId): Deeds => {
    const known = seats.get(seat) ?? { cast: [], attacked: [], out: null }
    seats.set(seat, known)
    return known
  }
  let between = false
  let life = 0
  const lost: ObjectId[] = []
  const returned: ObjectId[] = []
  // The viewer's own turn is no news: the summary starts with the turn after it.
  let mine = from >= 0
  for (const entry of log.slice(Math.max(from + 1, 0), at)) {
    const event = told(entry)
    if (event === null) continue
    if ('TurnBegan' in event) {
      mine = false
      between = true
    }
    if (mine) continue
    if ('SpellCast' in event && event.SpellCast.player !== viewer)
      deedsOf(event.SpellCast.player).cast.push(event.SpellCast.object)
    if ('AttackersDeclared' in event && event.AttackersDeclared.player !== viewer)
      deedsOf(event.AttackersDeclared.player).attacked.push(
        ...event.AttackersDeclared.attackers
          .filter(([, target]) => 'Player' in target && target.Player === viewer)
          .map(([id]) => id),
      )
    if ('PlayerLost' in event && event.PlayerLost.player !== viewer)
      deedsOf(event.PlayerLost.player).out = event.PlayerLost.reason
    if ('LifeLost' in event && event.LifeLost.player === viewer) life -= event.LifeLost.amount
    if ('DamageDealt' in event) life -= lifeOf(event.DamageDealt, viewer)
    if ('LifeGained' in event && event.LifeGained.player === viewer) life += event.LifeGained.amount
    // Exiled and returned is not lost: it stands there again.
    if ('ZoneChanged' in event && event.ZoneChanged.to === 'Battlefield')
      for (const gone of [lost, returned]) {
        const at = gone.indexOf(event.ZoneChanged.object)
        if (at >= 0) gone.splice(at, 1)
      }
    if (
      'ZoneChanged' in event &&
      event.ZoneChanged.from === 'Battlefield' &&
      names.owner?.(event.ZoneChanged.object) === viewer
    )
      (inHand(event.ZoneChanged.to) ? returned : lost).push(event.ZoneChanged.object)
  }
  const lines = [...seats].flatMap(([seat, { cast, attacked, out }]) => {
    const did = [
      ...(cast.length === 0 ? [] : [`cast ${namesOf(cast, names)}`]),
      ...(attacked.length === 0 ? [] : [`attacked you with ${namesOf(attacked, names)}`]),
      ...(out === null ? [] : [describeLoss(out, names.fall?.(seat), { seat, name: names.seat })]),
    ]
    return did.length === 0 ? [] : [`${names.seat(seat)}: ${did.join('; ')}`]
  })
  const own = [
    ...(life === 0 ? [] : [`${life > 0 ? '+' : '−'}${Math.abs(life)} life`]),
    ...(lost.length === 0 ? [] : [`lost ${namesOf(lost, names)}`]),
    ...(returned.length === 0 ? [] : [`back in hand: ${namesOf(returned, names)}`]),
  ]
  if (own.length > 0) lines.push(`You: ${own.join('; ')}`)
  return lines.length === 0 && between ? ['No spells, and nobody attacked you'] : lines
}
