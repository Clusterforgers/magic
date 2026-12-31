/**
 * What the game holds for the whole table and for a seat beyond its cards, in words (pure): day and night, what waits or
 * lasts with no card to show it (`StateView.lasting`), and the designations of a player: the monarch, the initiative,
 * the city's blessing and their dungeon.
 */
import type {
  DayNight,
  LastingView,
  ObjectId,
  PlayerId,
  PlayerView,
  StateView,
  TurnView,
} from '@/protocol/generated'
import { durationWords } from './doing'
import type { DoingContext } from './doing'

/** One line of the table's list. */
export interface StandingLine {
  key: string
  /** "Silence", "Sneak Attack", "Night". */
  title: string
  /** What it does. */
  text: string
  /** "Until end of turn", "For the rest of the game"; empty where the text says it, for a trigger that waits and for day and night. */
  until: string
  /** Who controls it; undefined for day and night. */
  seat?: PlayerId
  /** The cards it names or comes from, for the board to point at. */
  ids: readonly ObjectId[]
}

const DAY: Record<DayNight, string> = {
  Day: 'It turns to night when a player casts no spell on their own turn.',
  Night: 'It turns to day when a player casts two spells on their own turn.',
}

const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1)
const ended = (text: string): string => (/[.!?]$/.test(text) ? text : `${text}.`)

const MODAL = /^(can|can't|may|must|don't|do|would|could|cannot|and|or|to|this|each)$/i

/** Words of a card about "you" and "your", with another player's name in their place: "Your opponents" is "Bo's opponents". */
function byName(text: string, by: PlayerId, at: Pick<DoingContext, 'name' | 'viewer'>): string {
  if (by === at.viewer) return text
  const name = at.name(by)
  return text
    .replace(/\byour\b/gi, `${name}'s`)
    .replace(/\byou don't\b/gi, `${name} doesn't`)
    .replace(/\byou ([a-z']+)/gi, (_, verb: string) =>
      MODAL.test(verb) ? `${name} ${verb}` : `${name} ${verb}s`,
    )
    .replace(/\byou\b/gi, name)
}

/** What waits or lasts, each once with how many alike: the game's own order. */
export function standingLines(
  lasting: readonly LastingView[],
  at: Pick<DoingContext, 'name' | 'viewer'>,
  /** What a card's lasting effect does to the players, in sentences ("Bo can't cast spells."). */
  said: (source: string) => readonly string[] = () => [],
): StandingLine[] {
  const lines = lasting.map((entry, index): StandingLine => {
    const until = entry.duration === undefined ? '' : durationWords(entry.duration, entry.controller, at)
    const does = entry.text === undefined ? undefined : byName(entry.text, entry.controller, at)
    // What a rule does to the players names them; else the words of its card, which may say until when themselves.
    const facts = said(entry.source)
    const rule = facts.length > 0 ? facts : does === undefined ? [] : [ended(capital(does))]
    const told = facts.length === 0 && does !== undefined && /\b(this turn|until|this combat)\b/i.test(does)
    const waits = entry.waits === true
    const kept = (entry.players ?? []).map(at.name)
    const about = kept.length === 0 ? '' : ` (${kept.join(', ')})`
    const text = waits
      ? `${ended(capital(does ?? 'An ability of it waits to happen'))}${about}`
      : rule.join(' ')
    return {
      key: `${index}:${entry.source}`,
      title: entry.source,
      text,
      until: waits || told ? '' : capital(until === '' ? 'for the rest of the game' : until),
      seat: entry.controller,
      ids: entry.about ?? (entry.id === undefined ? [] : [entry.id]),
    }
  })
  const seen = new Map<string, { line: StandingLine; count: number }>()
  for (const line of lines) {
    const same = `${line.title}|${line.text}|${line.until}|${line.seat ?? ''}`
    const known = seen.get(same)
    if (known === undefined) seen.set(same, { line, count: 1 })
    else
      seen.set(same, {
        line: { ...known.line, ids: [...known.line.ids, ...line.ids] },
        count: known.count + 1,
      })
  }
  return [...seen.values()].map(({ line, count }) =>
    count === 1 ? line : { ...line, title: `${line.title} ×${count}` },
  )
}

/** Whether anything stands for the whole table: day, night, or a rule or trigger that lasts or waits. */
export const hasStanding = (view: Pick<StateView, 'turn' | 'lasting'> | null): boolean =>
  view !== null && (view.turn.day_night !== undefined || (view.lasting ?? []).length > 0)

/** Day or night as a line; null while it is neither. */
export function dayLine(day: DayNight | undefined): StandingLine | null {
  return day === undefined ? null : { key: 'day', title: day, text: DAY[day], until: '', ids: [] }
}

/** A designation only one player has at a time, a mark beside their name. */
export interface CrownFact {
  key: 'monarch' | 'initiative'
  label: string
  /** "Bo is the monarch: ...". */
  detail: string
}

/** The monarch and the initiative where `seat` holds them. */
export function crownFacts(
  turn: Pick<TurnView, 'monarch' | 'initiative'> | undefined,
  seat: PlayerId,
  owner: string,
): CrownFact[] {
  const facts: CrownFact[] = []
  if (turn?.monarch === seat)
    facts.push({
      key: 'monarch',
      label: 'Monarch',
      detail: `${owner} is the monarch: ${owner} draws a card at each of their end steps. A creature that deals combat damage to them takes the crown for its player.`,
    })
  if (turn?.initiative === seat)
    facts.push({
      key: 'initiative',
      label: 'Initiative',
      detail: `${owner} has the initiative: ${owner} goes a room further into Undercity at each of their upkeeps. A creature that deals combat damage to them takes it for its player.`,
    })
  return facts
}

/** The dungeon and room of a seat, the text of the room and where it goes on. */
export function dungeonWords(owner: string, dungeon: NonNullable<PlayerView['dungeon']>): string {
  const next = dungeon.next ?? []
  const on = next.length === 0 ? 'It is the last room' : `Next: ${next.join(' or ')}`
  return `${owner} is in ${dungeon.name}, in the room ${ended(dungeon.room)} ${ended(dungeon.text)} ${on}.`
}
