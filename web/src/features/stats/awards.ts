/** The awards of one finished game: what stood out at that table, spread over its players (docs/player-stats.md, Awards). */
import type { GameStats, SeatStats, StatKey } from '@/protocol/generated'

/** Most awards a game gives. */
export const MAX_AWARDS = 3

/** An award of one game. */
export interface Award {
  id: string
  title: string
  seat: number
  /** What it was given for. */
  text: string
}

interface AwardRule {
  id: string
  title: string
  key: StatKey
  /** The least that earns it. */
  least: number
  text: (value: number, seat: SeatStats) => string
}

/** The awards for the most of one thing. None is about losing. */
export const AWARDS: readonly AwardRule[] = [
  {
    id: 'hit',
    title: 'Biggest hit',
    key: 'biggest_hit',
    least: 8,
    text: (n, { hit_card: card }) => (card === undefined ? `${n} damage at once` : `${n} with ${card.name}`),
  },
  {
    id: 'crowd',
    title: 'Biggest crowd',
    key: 'most_creatures',
    least: 6,
    text: (n) => `${n} creatures at once`,
  },
  { id: 'tokens', title: 'Token factory', key: 'tokens', least: 5, text: (n) => `${n} tokens made` },
  {
    id: 'no',
    title: 'Said no the most',
    key: 'counterspells',
    least: 2,
    text: (n) => `${n} spells countered`,
  },
  {
    id: 'tidy',
    title: 'Best tidy-up',
    key: 'removal',
    least: 3,
    text: (n) => `${n} cards of others removed`,
  },
  { id: 'cards', title: 'Most cards', key: 'extra_cards', least: 6, text: (n) => `${n} extra cards drawn` },
  { id: 'life', title: 'Most life gained', key: 'life_gained', least: 8, text: (n) => `${n} life gained` },
  { id: 'busy', title: 'Busiest hands', key: 'spells_cast', least: 8, text: (n) => `${n} spells cast` },
  { id: 'wall', title: 'Best wall', key: 'blocks', least: 4, text: (n) => `${n} blocks` },
  { id: 'swing', title: 'Most attacks', key: 'attacks', least: 8, text: (n) => `${n} attackers sent` },
]

/** Attackers sent at one player, and their share of all, that make a grudge. */
const GRUDGE_ATTACKS = 5
const GRUDGE_SHARE = 0.6

interface Candidate extends Award {
  /** How far ahead of the next one; the clearest awards are given first. */
  clear: number
}

/** The candidates of a rule: the one seat with the most, if nobody ties it. */
function most(rule: AwardRule, seats: readonly SeatStats[]): Candidate[] {
  const ranked = seats.toSorted((a, b) => (b.values[rule.key] ?? 0) - (a.values[rule.key] ?? 0))
  const [first, second] = ranked
  const value = first?.values[rule.key] ?? 0
  const next = second?.values[rule.key] ?? 0
  if (first === undefined || first.bot || value < rule.least || value === next) return []
  return [
    {
      id: rule.id,
      title: rule.title,
      seat: first.seat,
      text: rule.text(value, first),
      clear: value / Math.max(1, next),
    },
  ]
}

/** Rounds of the table a player stays unhurt for at least, to be called untouched. */
const UNTOUCHED_ROUNDS = 3

/** The one player whom an opponent hurt last, long after the first rounds and after everybody else. */
function untouched({ seats, turns }: GameStats): Candidate[] {
  // An account that hides its numbers sends none, and the page tells nothing of it.
  const known = seats.filter((seat) => !seat.bot && Object.keys(seat.values).length > 0)
  const hurt = (seat: SeatStats): number => seat.hurt_on_turn ?? turns + 1
  const [first, second] = known.toSorted((a, b) => hurt(b) - hurt(a))
  if (first === undefined || hurt(first) <= UNTOUCHED_ROUNDS * seats.length) return []
  if (second !== undefined && hurt(second) === hurt(first)) return []
  const text =
    first.hurt_on_turn === undefined
      ? 'nobody ever hit them'
      : `nobody hit them before turn ${first.hurt_on_turn}`
  const clear = hurt(first) / Math.max(1, second === undefined ? turns : hurt(second))
  return [{ id: 'untouched', title: 'Untouched', seat: first.seat, text, clear }]
}

function special(seats: readonly SeatStats[]): Candidate[] {
  return seats
    .filter((seat) => !seat.bot)
    .flatMap((seat): Candidate[] => {
      const found: Candidate[] = []
      if (seat.values.first_blood === 1)
        found.push({
          id: 'first',
          title: 'First blood',
          seat: seat.seat,
          text: 'dealt the first damage',
          clear: 1.5,
        })
      const life = seat.values.lowest_life
      if (seat.place === 1 && life !== undefined && life > 0 && life <= 5)
        found.push({
          id: 'close',
          title: 'Closest call',
          seat: seat.seat,
          text: `down to ${life} life, and still won`,
          clear: 4,
        })
      const all = seat.against.reduce((sum, one) => sum + one.attacks, 0)
      const foe = seat.against.find(
        (one) => one.attacks >= GRUDGE_ATTACKS && one.attacks >= all * GRUDGE_SHARE,
      )
      const name = seats.find((one) => one.seat === foe?.seat)?.name
      // Against one opponent every attack goes to the same player, which is no choice.
      if (seats.length > 2 && foe !== undefined && name !== undefined)
        found.push({
          id: 'grudge',
          title: 'Had a favourite',
          seat: seat.seat,
          text: `${foe.attacks} of ${all} attackers went to ${name}`,
          clear: 1.8,
        })
      return found
    })
}

/**
 * Up to three awards, each for another player: the clearest first, so that a night of games gives everybody some. Bots
 * take part in the comparison and get none.
 */
export function awardsOf(game: GameStats): Award[] {
  const candidates = [
    ...special(game.seats),
    ...untouched(game),
    ...AWARDS.flatMap((rule) => most(rule, game.seats)),
  ].toSorted((a, b) => b.clear - a.clear)
  const given: Award[] = []
  for (const { clear: _, ...award } of candidates) {
    if (given.length === MAX_AWARDS) break
    if (given.some((one) => one.seat === award.seat || one.id === award.id)) continue
    given.push(award)
  }
  return given
}
