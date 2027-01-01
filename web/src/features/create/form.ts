/** The create-game form as plain data: defaults, edits, the server's own checks, and the request body. */
import { requestRules, rulesFromTexts } from '@/lib/houseRules'
import type { GameFormat, RuleTexts } from '@/lib/houseRules'
import { COMMANDER_POD, MAX_FORM_SEATS, MAX_NAME_CHARS, MIN_SEATS } from '@/lib/limits'
import { defaultTeams, GIANT_SEATS, MIN_TEAM_SEATS, seatsProblem } from '@/lib/teams'
import type { GameMode } from '@/lib/teams'
import type { BotLevel, CreateGameRequest, DeckInfo } from '@/net/api'
import type { PreconListItem, TeamMode, Teams, Visibility } from '@/protocol/generated'

/** One seat in the form; `id` is a stable key that is never reused, so edits stay with their seat when another goes. */
export interface SeatDraft {
  id: number
  name: string
  deck: string
}

/** The whole form. */
export interface Draft {
  seats: SeatDraft[]
  nextId: number
  /** Who may find the game when its other seats are open; a game with a link per seat is always invite only. */
  visibility: Visibility
  /** Every seat is named here and gets its own link, as before open seats: the game is invite only and holds them all. */
  links: boolean
  /** The format the game is made in. */
  format: GameFormat
  /** The house rules being edited, as field text by rule id; an empty text keeps the format's value. */
  rules: RuleTexts
  /** How many seats after the creator's a bot plays; never more than the other seats (`botsOf`). */
  bots: number
  /** How well the bots play. */
  botLevel: BotLevel
  /** Free-for-all, or one of the team modes with the engine's default teams. */
  mode: GameMode
}

/** What is wrong with one seat, in words for the person filling in the form; null for fine. */
export interface SeatProblems {
  name: string | null
  deck: string | null
}

/** The seats a new game of `format` starts with. */
export const startSeats = (format: GameFormat): number => (format === 'commander' ? COMMANDER_POD : MIN_SEATS)

/** The DOM id of seat `id`'s name field; the form focuses it after the seat is added. */
export const nameFieldId = (id: number): string => `seat-${id}-name`

// The same set the server refuses (`is_unsafe_in_names` in crates/mtg-server/src/api.rs): control characters,
// zero-width and direction-changing marks, which could make a name pose as other text in the game log.
const UNSAFE_IN_NAMES = /[\p{Cc}​-‏‪-‮⁠-⁤⁦-⁩﻿]/u

const defaultName = (taken: ReadonlySet<string>): string => {
  for (let n = 1; ; n += 1) {
    if (!taken.has(`Player ${n}`)) return `Player ${n}`
  }
}

// The deck fewest seats use so far, the first one on a tie: two seats start on different decks while there are some.
function leastUsedDeck(seats: readonly SeatDraft[], decks: readonly DeckInfo[]): string {
  const uses = (id: string): number => seats.filter((seat) => seat.deck === id).length
  let best = decks[0]
  for (const deck of decks) {
    if (best === undefined || uses(deck.id) < uses(best.id)) best = deck
  }
  return best?.id ?? ''
}

function withSeat(draft: Draft, decks: readonly DeckInfo[]): Draft {
  const taken = new Set(draft.seats.map((seat) => seat.name))
  const seat: SeatDraft = {
    id: draft.nextId,
    name: defaultName(taken),
    deck: leastUsedDeck(draft.seats, decks),
  }
  return { ...draft, seats: [...draft.seats, seat], nextId: draft.nextId + 1 }
}

/**
 * The form as first shown: a Commander game (a pod of four seats, or two in Normal) with seats named Player 1, Player 2,
 * ..., on different decks while the server has them, listed in the game browser, the other seats open. `host`, the signed-in creator's username, names the first
 * seat, which is the creator's own.
 */
export function defaultDraft(
  decks: readonly DeckInfo[],
  host?: string,
  format: GameFormat = 'commander',
): Draft {
  let draft: Draft = {
    seats: [],
    nextId: 0,
    visibility: 'public',
    links: false,
    format,
    rules: {},
    bots: 0,
    botLevel: 'normal',
    mode: 'free_for_all',
  }
  for (let i = 0; i < startSeats(format); i += 1) draft = withSeat(draft, decks)
  const first = draft.seats[0]
  return host === undefined || first === undefined ? draft : editSeat(draft, first.id, { name: host })
}

/** The count a typed text names, or null when it is not a whole number from `MIN_SEATS` to `MAX_FORM_SEATS`. */
export function seatsTyped(text: string): number | null {
  const count = Number(text)
  return text.trim() !== '' && Number.isInteger(count) && count >= MIN_SEATS && count <= MAX_FORM_SEATS
    ? count
    : null
}

/** The form with one more seat. */
export function addSeat(draft: Draft, decks: readonly DeckInfo[]): Draft {
  return withSeat(draft, decks)
}

/** The form without seat `id`, or as it was when only `MIN_SEATS` are left. */
export function removeSeat(draft: Draft, id: number): Draft {
  if (draft.seats.length <= MIN_SEATS) return draft
  return { ...draft, seats: draft.seats.filter((seat) => seat.id !== id) }
}

/** The form with `count` seats (from `MIN_SEATS` to `MAX_FORM_SEATS`): new ones at the end, or the last ones gone. A count that is not a number leaves it as it was. */
export function resizeSeats(draft: Draft, decks: readonly DeckInfo[], count: number): Draft {
  if (!Number.isFinite(count)) return draft
  const target = Math.min(MAX_FORM_SEATS, Math.max(MIN_SEATS, Math.trunc(count)))
  if (target === draft.seats.length) return draft
  let next = draft
  while (next.seats.length < target) next = withSeat(next, decks)
  return next.seats.length > target ? { ...next, seats: next.seats.slice(0, target) } : next
}

/** The form with seat `id` changed by `change`. */
export function editSeat(draft: Draft, id: number, change: Partial<Pick<SeatDraft, 'name' | 'deck'>>): Draft {
  return { ...draft, seats: draft.seats.map((seat) => (seat.id === id ? { ...seat, ...change } : seat)) }
}

/** The form with who may find the game changed. */
export function chooseVisibility(draft: Draft, visibility: Visibility): Draft {
  return { ...draft, visibility }
}

/**
 * The form in another format. The seat count follows: a count the old format started with becomes the new format's, any
 * other stays. A link per seat is the earlier Normal flow, so it ends; the rules
 * typed stay with the form.
 */
export function chooseFormat(draft: Draft, decks: readonly DeckInfo[], format: GameFormat): Draft {
  if (format === draft.format) return draft
  // A team mode keeps its seats: they were chosen for the teams.
  const kept = draft.mode !== 'free_for_all' || draft.seats.length !== startSeats(draft.format)
  const wanted = kept ? draft.seats.length : startSeats(format)
  const next: Draft = { ...draft, format, links: format === 'commander' ? false : draft.links }
  return resizeSeats(next, decks, wanted)
}

/**
 * The form in another mode. Two-Headed Giant takes 4 seats; Teams takes an even count of 4 or more, so an odd count
 * gains a seat and a smaller one grows to 4. Free-for-all keeps the seats.
 */
export function chooseMode(draft: Draft, decks: readonly DeckInfo[], mode: GameMode): Draft {
  if (mode === draft.mode) return draft
  const next: Draft = { ...draft, mode }
  const count = draft.seats.length
  if (mode === 'two_headed_giant') return resizeSeats(next, decks, GIANT_SEATS)
  if (mode === 'teams') return resizeSeats(next, decks, Math.max(MIN_TEAM_SEATS, count + (count % 2)))
  return next
}

/** Why the seats do not fit the mode, in words; null when they do. */
export const modeProblem = (draft: Draft): string | null => seatsProblem(draft.mode, draft.seats.length)

/** The form with the text of one house rule changed. */
export function editRule(draft: Draft, id: string, text: string): Draft {
  return { ...draft, rules: { ...draft.rules, [id]: text } }
}

/** The bots the game is made with: those asked for, at most every seat but the creator's, none with a link per seat. */
export const botsOf = (draft: Draft): number =>
  draft.links ? 0 : Math.max(0, Math.min(draft.bots, draft.seats.length - 1))

/** The form with `count` bots. */
export function chooseBots(draft: Draft, count: number): Draft {
  return Number.isInteger(count) && count >= 0 ? { ...draft, bots: count } : draft
}

/** The form with its bots playing at `level`. */
export function chooseBotLevel(draft: Draft, level: BotLevel): Draft {
  return { ...draft, botLevel: level }
}

/**
 * The precons `count` Commander bots play, as deck ids (`precon:<code>`): drawn evenly from every Commander precon a game
 * takes but `own`, the creator's, each once and again from the start when there are fewer than bots.
 */
export function pickBotPrecons(
  precons: readonly PreconListItem[],
  count: number,
  own: string | null = null,
  random: () => number = Math.random,
): string[] {
  const usable = precons.filter((precon) => precon.playable && precon.format === 'commander')
  const others = usable.filter((precon) => `precon:${precon.code}` !== own)
  const ordered = (others.length === 0 ? usable : others)
    .map((precon) => ({ precon, key: random() }))
    .sort((a, b) => a.key - b.key)
    .map((entry) => entry.precon)
  if (ordered.length === 0) return []
  return Array.from({ length: count }, (_, at) => `precon:${ordered[at % ordered.length]?.code ?? ''}`)
}

/** The form with a link for every seat turned on or off; what was typed stays. */
export function chooseLinks(draft: Draft, links: boolean): Draft {
  return { ...draft, links }
}

/** Why `name` would be refused, or null. Names are trimmed first, as the server does, and counted in characters. */
export function nameProblem(name: string): string | null {
  const trimmed = name.trim()
  const length = [...trimmed].length
  if (length === 0) return 'Enter a name for this seat.'
  if (length > MAX_NAME_CHARS) return `Use at most ${MAX_NAME_CHARS} characters (this one has ${length}).`
  if (UNSAFE_IN_NAMES.test(trimmed)) return 'Remove control or invisible characters from the name.'
  return null
}

/**
 * What is wrong with each seat, keyed by seat id; seats without trouble have both fields null. Without a link per
 * seat only the first seat is the creator's to fill in: the others are open and named by whoever takes them.
 */
export function problemsOf(draft: Draft, decks: readonly DeckInfo[]): Map<number, SeatProblems> {
  const known = new Set(decks.map((deck) => deck.id))
  // A Commander game asks for no deck here: the creator chooses one in the lobby, where each shows whether it plays.
  const wantsDeck = draft.format === 'normal'
  return new Map(
    draft.seats.map((seat, index): [number, SeatProblems] => [
      seat.id,
      draft.links || index === 0
        ? { name: nameProblem(seat.name), deck: !wantsDeck || known.has(seat.deck) ? null : 'Choose a deck.' }
        : { name: null, deck: null },
    ]),
  )
}

/** How many seats have something wrong. */
export function problemCount(problems: ReadonlyMap<number, SeatProblems>): number {
  return [...problems.values()].filter((p) => p.name !== null || p.deck !== null).length
}

/** What is wrong with each house rule's text, by rule id; empty when every text is fine. */
export function ruleProblems(draft: Draft): Readonly<Record<string, string>> {
  return rulesFromTexts(draft.rules, draft.format, draft.seats.length).problems
}

/**
 * The teams of a new table with `bots` after the creator's seat. In Two-Headed Giant, where a team takes its turns
 * together, the other head of the creator is the first friend to come: the bots fill the other team first.
 */
function teamsOf(mode: TeamMode, count: number, bots: number): Teams {
  const teams = defaultTeams(mode, count)
  if (mode !== 'two_headed_giant' || bots === 0) return teams
  // One bot leaves the last seat of the other team to a friend.
  return { mode, seats: bots === 1 ? [0, 1, 0, 1] : [0, 1, 1, 0] }
}

/**
 * The body for `POST /api/games`: the format, names trimmed and the house rules that differ from the format's, with
 * the teams of a team mode (`teamsOf`). A link
 * per seat holds every seat, each with the deck the form gave it, and is invite only. Otherwise only the creator's seat
 * is held, with its deck in a Normal game and none in Commander (the lobby's chooser judges decks against the table),
 * and the others, which the server never reads a name for, go out as `Player N` with no deck: whoever takes a seat
 * chooses its deck in the lobby. The seats right after the creator's are the bots (`botsOf`), held, each with a deck:
 * `botDecks` in order (the precons of a Commander game), else the deck the form gave the seat, all at the form's level.
 */
export function toRequest(draft: Draft, botDecks: readonly string[] = []): CreateGameRequest {
  const typed = requestRules(draft.rules, draft.format, draft.seats.length)
  const house =
    draft.mode === 'free_for_all'
      ? typed
      : { ...typed, teams: teamsOf(draft.mode, draft.seats.length, botsOf(draft)) }
  const rules = house === undefined ? {} : { house_rules: house }
  const bots = botsOf(draft)
  if (draft.links) {
    return {
      format: draft.format,
      seats: draft.seats.map((seat) => ({ name: seat.name.trim(), deck: seat.deck })),
      visibility: 'invite',
      ...rules,
    }
  }
  return {
    format: draft.format,
    seats: draft.seats.map((seat, index) => {
      if (index !== 0 && index <= bots)
        return { name: 'Bot', deck: botDecks[index - 1] ?? seat.deck, bot: true, level: draft.botLevel }
      if (index !== 0) return { name: `Player ${index + 1}` }
      return draft.format === 'normal'
        ? { name: seat.name.trim(), deck: seat.deck }
        : { name: seat.name.trim() }
    }),
    visibility: draft.visibility,
    held: 1 + bots,
    ...rules,
  }
}
