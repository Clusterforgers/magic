/** The words and the picture of a replay's moments: what a friend would say at the table (`docs/replays.md`, Moments). */
import {
  BanIcon,
  BombIcon,
  BookOpenIcon,
  CrownIcon,
  GrabIcon,
  HeartCrackIcon,
  HeartPulseIcon,
  SkullIcon,
  SparklesIcon,
  SwordsIcon,
  TrophyIcon,
  UsersIcon,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { winningSeats } from '@/lib/teams'
import type { GameResult, MomentKind, PlayerId, ReplayMoment, Teams } from '@/protocol/generated'

export const MOMENT_ICON: Record<MomentKind, LucideIcon> = {
  End: TrophyIcon,
  Knockout: SkullIcon,
  BigHit: SwordsIcon,
  BoardWipe: BombIcon,
  Comeback: HeartPulseIcon,
  CloseCall: HeartCrackIcon,
  SpellStorm: SparklesIcon,
  Swarm: UsersIcon,
  BigDraw: BookOpenIcon,
  Denied: BanIcon,
  Theft: GrabIcon,
  Commander: CrownIcon,
}

/** Whether the page knows this kind of moment; a newer server may send others, which are left out. */
export const isKnownKind = (kind: string): kind is MomentKind => Object.hasOwn(MOMENT_ICON, kind)

/** Who and what the words are about. */
export interface MomentNames {
  seat(seat: PlayerId): string
  /** The winner's or the winning team's name; null for a draw or a game without a result. */
  winner: string | null
  result: GameResult | null
}

/** "Ann", "Ann and Bo": who won, as the words of the last moment say it; null for a draw or no result. */
export function winnerText(
  result: GameResult | null,
  teams: Teams | null | undefined,
  name: (seat: PlayerId) => string,
): string | null {
  const names = winningSeats(result, teams).map(name)
  return names.length <= 1 ? (names[0] ?? null) : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`
}

/** The front name of a card, as people say it: "Atraxa" for "Atraxa, Praetors' Voice". */
export function shortCard(card: string): string {
  const front = card.split(' // ')[0] ?? card
  const comma = front.indexOf(', ')
  return comma > 0 ? front.slice(0, comma) : front
}

/** A moment in one short sentence without a full stop. */
export function momentText(moment: ReplayMoment, names: MomentNames): string {
  const who = names.seat(moment.seat)
  const whom = moment.against === null ? null : names.seat(moment.against)
  const card = moment.card === null ? null : shortCard(moment.card)
  const on = moment.on === null || moment.on === undefined ? null : shortCard(moment.on)
  // "Bo's Craterhoof Behemoth", or "Bo" where no one card did it.
  const doer = card === null ? who : `${who}’s ${card}`
  const amount = moment.amount ?? 0
  switch (moment.kind) {
    case 'End': {
      if (names.result === 'Draw') return 'The game ends in a draw'
      const winner = names.winner ?? who
      if (amount === 0) return `${winner} ${winner.includes(' and ') ? 'win' : 'wins'} the game`
      const team = winner !== who
      const hit = card === null ? `a hit for ${amount}` : `${team ? doer : card} for ${amount}`
      return `${winner} ${winner.includes(' and ') ? 'win' : 'wins'} with ${hit}`
    }
    case 'Knockout':
      if (whom === null) return `${who} is out of the game`
      return `${doer} knocks out ${whom}`
    case 'BigHit':
      return `${doer} hits ${whom ?? 'the table'} for ${amount}`
    case 'BoardWipe':
      return whom === null
        ? `${doer} sweeps the table: ${amount} gone`
        : `${doer} sweeps ${whom}’s board: ${amount} gone`
    case 'Comeback':
      return `${who} is back from ${amount} life`
    case 'CloseCall':
      return `${who} lives at ${amount}`
    case 'SpellStorm':
      return `${who} casts ${amount} spells in one turn`
    case 'Swarm':
      return `${doer} brings ${amount} creatures at once`
    case 'BigDraw':
      return `${doer} draws ${amount} cards`
    case 'Denied':
      return `${doer} counters ${whom === null ? '' : `${whom}’s `}${on ?? 'spell'}`
    case 'Theft':
      return `${doer} takes ${whom === null ? '' : `${whom}’s `}${on ?? 'card'}`
    case 'Commander':
      return card === null ? `${who}’s commander arrives` : `${doer} arrives`
  }
}
