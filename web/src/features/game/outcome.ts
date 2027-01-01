/** Words for how a game ended: the headline for this seat, and what happened to each player. */
import { joinNames } from '@/features/games/format'
import { shortCard } from '@/lib/shortCard'
import { memberNames, teamLabel, teamMembers, teamName, teamOf, winningSeats } from '@/lib/teams'
import type { Fall, GameResult, LossReason, PlayerId, PlayerView, Teams } from '@/protocol/generated'
import { loopDrawLine as loopDrawText } from '@/features/table/loopText'
import { sentenceCase, speak, VIEWER, voiced } from '@/features/table/speech'

type Names = (seat: PlayerId) => string

/** Whose a player's downfall was and who names it: the seat that fell and the namer of the seats. */
export interface FallNames {
  seat: PlayerId
  name: Names
}

const whose = (fall: Fall, { seat, name }: FallNames): string => {
  const by = name(fall.by)
  return fall.by === seat ? `${by === VIEWER ? 'your' : 'their'} own` : `${by}'s`
}

/** What a player fell to, as people say it: "Cy's attack with Ghalta for 12", "Bo's Fireball for 7"; null where only the reason is known. */
function fallWords(fall: Fall, names: FallNames): string | null {
  const card = fall.card === undefined ? null : shortCard(fall.card)
  const count = fall.amount > 0 ? ` for ${fall.amount}` : ''
  switch (fall.how) {
    case 'Attack':
      return `${whose(fall, names)} attack${card === null ? '' : ` with ${card}`}${count}`
    case 'Effect':
      return card === null ? null : `${whose(fall, names)} ${card}${count}`
    case 'Commander':
      return `${fall.amount} damage from ${whose(fall, names)} commander${card === null ? '' : ` ${card}`}`
    case 'Poison':
      return `${fall.amount} poison counters, the last from ${whose(fall, names)} ${card ?? 'creatures'}`
    case 'Payment':
      return null
  }
}

/** How a player lost, as a phrase that follows their name ("Bo conceded"); with `fall` and `names`, by whom and by what. */
export function describeLoss(reason: LossReason, fall?: Fall, names?: FallNames): string {
  if (fall !== undefined && names !== undefined) {
    if (fall.how === 'Payment')
      return `paid ${whose(fall, names).replace(' own', '')} last ${fall.amount} life`
    const words = fallWords(fall, names)
    if (words !== null) return `${fall.amount > 0 ? 'fell' : 'lost'} to ${words}`
  }
  if (typeof reason !== 'string') return `lost: ${reason.Format}`
  switch (reason) {
    case 'ZeroLife':
      return 'ran out of life'
    case 'EmptyLibrary':
      return 'had to draw from an empty library'
    case 'Poison':
      return 'had too many poison counters'
    case 'Conceded':
      return 'conceded'
    case 'CommanderDamage':
      return 'lost to commander damage'
    case 'OpponentReachedLife':
      return 'lost to a player at the winning life total'
    case 'LeaderFell':
      return 'fell with their leader'
  }
}

/** How a player left, in as few words as one line of their pod holds: the word "Out" stands above it. */
export function lossNote(reason: LossReason, fall?: Fall, names?: FallNames): string {
  if (fall !== undefined && names !== undefined && fall.by !== names.seat) {
    if (fall.how === 'Attack') return `${whose(fall, names)} attack for ${fall.amount}`
    if (fall.how === 'Commander') return `${whose(fall, names)} commander, ${fall.amount} damage`
    const words = fall.how === 'Effect' ? fallWords(fall, names) : null
    if (words !== null) return words
  }
  if (typeof reason !== 'string') return reason.Format
  switch (reason) {
    case 'ZeroLife':
      return 'Ran out of life'
    case 'EmptyLibrary':
      return 'Empty library'
    case 'Poison':
      return 'Too much poison'
    case 'Conceded':
      return 'Conceded'
    case 'CommanderDamage':
      return 'Commander damage'
    case 'OpponentReachedLife':
      return "A rival's life won"
    case 'LeaderFell':
      return 'Fell with their leader'
  }
}

/** What a screen needs to say about one seat at the end. */
export interface SeatOutcome {
  seat: PlayerId
  name: string
  you: boolean
  /** "Winner", "Draw", the way the seat lost, or "Still in" when the game ended around them. */
  status: string
  life: number
  /** The seat's team, or null at a table without teams. */
  team: number | null
}

/** The result, from the point of view of one seat. */
export interface Outcome {
  headline: string
  /** What happened, in a sentence or two, or null when there is nothing to add. */
  detail: string | null
}

// "A", "A and B", "A, B and C", with a full stop; null for nothing.
function sentence(parts: readonly string[]): string | null {
  if (parts.length === 0) return null
  const head = parts.slice(0, -1)
  const tail = parts.slice(-1)
  return `${head.length === 0 ? '' : `${head.join(', ')} and `}${tail.join('')}.`
}

/** "Team 1 wins — Ann & Bo", or "Team 1 wins" when the members are not known. */
export function teamWinText(team: number, teams: Teams | null | undefined, name: Names): string {
  const members = teamMembers(teams, team)
  const words = `${teamLabel(team)} wins`
  return members.length === 0 ? words : `${words} — ${memberNames(members.map(name))}`
}

// The losses the result tells: your own, and the last ones, which ended the game; every loss where the turns are not known.
function toldLosses(players: readonly PlayerView[], me: PlayerId | null): PlayerView[] {
  const lost = players.filter((player) => player.lost !== null)
  const last = Math.max(...lost.map((player) => player.lost_turn ?? Infinity))
  return lost.filter((player) => player.seat === me || (player.lost_turn ?? Infinity) === last)
}

/** How `player` lost, as a phrase that follows their name; `name` names the seats, the viewer's own as "you". */
const lossOf = (player: PlayerView, name: Names): string =>
  player.lost === null ? '' : describeLoss(player.lost, player.fall, { seat: player.seat, name })

/**
 * The losses as sentences without a full stop. A team that shares its life falls once, however many players it has: it
 * is named as a whole, with the fall of the member whose loss says how. One player's concession takes both out
 * (CR 810.8a) and the view does not say whose it was. The viewer comes first, and players who lost the same way share one
 * line ("You, Cy and Di conceded").
 */
function lossLines(
  lost: readonly PlayerView[],
  me: PlayerId | null,
  teams: Teams | null | undefined,
  name: Names,
): string[] {
  const told = voiced(name, me)
  const fallen = new Set<number>()
  const ordered = [...lost].sort((a, b) => Number(b.seat === me) - Number(a.seat === me))
  const alone = new Map<string, string[]>()
  const lines = ordered.flatMap((player): (() => string)[] => {
    const team = teamOf(teams, player.seat)
    const members = lost.filter(({ seat }) => teamOf(teams, seat) === team)
    const whole =
      team !== null &&
      teams?.mode === 'two_headed_giant' &&
      members.length > 1 &&
      members.length === teamMembers(teams, team).length
    if (!whole) {
      const how = lossOf(player, told)
      const same = alone.get(how)
      // "their" means one of them, so such a loss keeps its own line.
      if (same !== undefined && !/\btheir\b/.test(how)) {
        same.push(told(player.seat))
        return []
      }
      const who = [told(player.seat)]
      alone.set(how, who)
      return [() => speak(`${joinNames(who)} ${how}`)]
    }
    if (fallen.has(team)) return []
    fallen.add(team)
    const teller = members.find(({ fall }) => fall !== undefined) ?? player
    const who = teamOf(teams, me ?? -1) === team ? 'Your team' : teamName(teams, team, name)
    return [() => `${who} ${speak(lossOf(teller, told))}`]
  })
  return lines.map((line) => line())
}

/**
 * Headline and detail of a finished game for the seat `me`; `players` may be empty when no view ever arrived. A team's
 * win names the team and its players, and is "Your team won" for each of them. A draw by a loop that would never end
 * (`loopDraw`, the loop's cards) says so.
 */
export function describeResult(
  result: GameResult,
  me: PlayerId | null,
  name: Names,
  players: readonly PlayerView[],
  teams?: Teams | null,
  loopDraw?: readonly string[] | null,
): Outcome {
  const lostNow = toldLosses(players, me)
  const how = sentence(lossLines(lostNow, me, teams, name))
  if (result === 'Draw' && loopDraw != null)
    return { headline: 'The game is a draw', detail: `${loopDrawText(loopDraw)}.` }
  if (result === 'Draw') return { headline: 'The game is a draw', detail: how ?? 'Nobody won.' }
  if ('Team' in result) {
    const won = `${teamWinText(result.Team, teams, name)}.`
    const detail = how === null ? won : `${won} ${how}`
    if (me !== null && winningSeats(result, teams).includes(me)) return { headline: 'Your team won', detail }
    const mine = me === null ? null : teamOf(teams, me)
    if (mine !== null) return { headline: 'You lost', detail }
    return { headline: won.slice(0, -1), detail: how }
  }
  if (result.Winner === me) return { headline: 'You won', detail: how }
  const won = `${name(result.Winner)} won.`
  const lost = me !== null && players.some((player) => player.seat === me && player.lost !== null)
  if (!lost) return { headline: `${name(result.Winner)} won`, detail: how }
  return { headline: 'You lost', detail: how === null ? won : `${won} ${how}` }
}

/** The shape of an ending, for the picture beside the headline: won or lost on the board, drawn, or conceded. */
export type EndKind = 'won' | 'lost' | 'drawn' | 'conceded'

/**
 * Which ending this game was. It ended by concession when every seat but the winner is out and one of them gave up;
 * a seat that leaves a running game concedes, so a leave is a concession too. Without a view there is no loss to
 * read, so the result alone says won, lost or drawn.
 */
export function endKind(
  result: GameResult,
  me: PlayerId | null,
  players: readonly PlayerView[],
  teams?: Teams | null,
): EndKind {
  const winners = winningSeats(result, teams)
  const others = players.filter((player) => !winners.includes(player.seat))
  const conceded =
    result !== 'Draw' &&
    others.length > 0 &&
    others.every((player) => player.lost !== null) &&
    others.some((player) => player.lost === 'Conceded')
  if (conceded) return 'conceded'
  if (result === 'Draw') return 'drawn'
  return me !== null && winners.includes(me) ? 'won' : 'lost'
}

/** One entry per seat for the results list. */
export function seatOutcomes(
  result: GameResult,
  me: PlayerId | null,
  name: Names,
  players: readonly PlayerView[],
  teams?: Teams | null,
): SeatOutcome[] {
  const winners = winningSeats(result, teams)
  return players.map((player) => {
    let status = 'Still in'
    // A team wins together, so a member who fell along the way is a winner too.
    if (result !== 'Draw' && 'Team' in result && winners.includes(player.seat)) status = 'Winner'
    else if (player.lost !== null) status = sentenceCase(speak(lossOf(player, voiced(name, me))))
    else if (result === 'Draw') status = 'Draw'
    else if (winners.includes(player.seat)) status = 'Winner'
    return {
      seat: player.seat,
      name: name(player.seat),
      you: player.seat === me,
      status,
      life: player.life,
      team: teamOf(teams, player.seat),
    }
  })
}
