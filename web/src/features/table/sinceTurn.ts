/** What the others did since the viewer's last turn, as the lines the log has under the head of the viewer's turn. */
import { NO_ROUND, roundAfter } from '@/play/round'
import type { Round } from '@/play/round'
import type { LogEntry } from '@/play/store'
import type { Event, ObjectId, PlayerId } from '@/protocol/generated'
import type { EventNames } from './eventText'
import { recapOf } from './recap'

/** The public event of an entry, when it has fields. */
const told = (entry: LogEntry | undefined): Exclude<Event, string> | null =>
  entry !== undefined && 'Public' in entry.event && typeof entry.event.Public !== 'string'
    ? entry.event.Public
    : null

const turnOf = (entry: LogEntry | undefined): PlayerId | undefined => {
  const event = told(entry)
  return event !== null && 'TurnBegan' in event ? event.TurnBegan.active : undefined
}

/** Who played a land, cast a spell or attacked by this line. */
const didOf = (entry: LogEntry): PlayerId | undefined => {
  const event = told(entry)
  if (event === null) return undefined
  if ('LandPlayed' in event) return event.LandPlayed.player
  if ('SpellCast' in event) return event.SpellCast.player
  return 'AttackersDeclared' in event ? event.AttackersDeclared.player : undefined
}

/** The lines of `round`; one that says so where somebody had a turn and nothing came of it. */
export function roundLines(round: Round, names: EventNames, viewer: PlayerId): string[] {
  const lines = recapOf(round, names, { viewer }).map(({ who, text }) => `${who}: ${text}`)
  return lines.length === 0 ? ['No spells and no attacks'] : lines
}

/**
 * The summary for the turn of `viewer` that begins at `at` in `log`: what each other seat cast and attacked, who is out,
 * what left the table and by whose doing, and what the round cost the viewer, since their turn before it. It tells
 * public events only. Empty before the viewer's second turn, unless the log no longer reaches back to the first, and in
 * an extra turn.
 */
export function sinceLastTurn(
  log: readonly LogEntry[],
  at: number,
  names: EventNames,
  viewer: PlayerId,
): string[] {
  const from = log.slice(0, at).findLastIndex((entry) => turnOf(entry) === viewer)
  if (from < 0 && (log[0]?.seq ?? 0) === 0) return []
  // The viewer's own turn is no news: the summary starts with the turn after it.
  const others = log.slice(from + 1, at).findIndex((entry) => turnOf(entry) !== undefined)
  // A log that no longer reaches back to the viewer's turn may begin within it: what they did themself says so.
  const ownStart = from < 0 && log.slice(0, Math.max(0, others)).some((entry) => didOf(entry) === viewer)
  const begun = from < 0 && !ownStart ? 0 : from + 1 + others
  if (from >= 0 && others < 0) return []
  // Who made each token: one that is gone is no object of the view any more.
  const maker = (id: ObjectId): PlayerId | undefined => {
    for (const entry of log) {
      const made = told(entry)
      if (made !== null && 'TokenCreated' in made && made.TokenCreated.object === id)
        return made.TokenCreated.controller
    }
    return undefined
  }
  const round = roundAfter(
    NO_ROUND,
    log.slice(begun, at).map((entry) => entry.event),
    (id) => {
      const seat = names.owner?.(id) ?? maker(id)
      return { name: names.card(id), seat, owner: seat }
    },
  )
  return roundLines(round, names, viewer)
}
