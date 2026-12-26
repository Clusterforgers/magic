/** The counters on a player (`PlayerView.counters`) as the chips of its seat: a symbol, the count and the words. Pure. */
import type { PlayerId, PlayerView, StateView } from '@/protocol/generated'
import { teammates } from '@/lib/teams'
import { counterName } from './cardModel'
import { damageLevel } from './commander'
import type { DamageLevel } from './commander'

/** The kinds of player counter drawn with an icon of their own; any other kind shows a short label instead. */
export type PlayerCounterIcon = 'poison' | 'rad' | 'energy' | 'experience' | 'ticket'

const ICON_KINDS: readonly string[] = ['poison', 'rad', 'energy', 'experience', 'ticket']

/** One kind of counter a player has. */
export interface PlayerCounterChip {
  /** The kind's name: "rad", "poison". */
  key: string
  /** The icon of a common kind; null for another kind, which shows `short`. */
  icon: PlayerCounterIcon | null
  /** The kind's name cut to four letters with a capital, for a kind without an icon: "Acor". */
  short: string
  count: number
  /** "3 rad counters", "1 poison counter". */
  words: string
}

const isIconKind = (name: string): name is PlayerCounterIcon => ICON_KINDS.includes(name)

/** "3 rad counters", "1 poison counter". */
export function playerCounterWords(name: string, count: number): string {
  return `${count} ${name} ${count === 1 ? 'counter' : 'counters'}`
}

/** The word beside a counter's number: "2 tickets", "4 poison"; the kinds the game counts by name alone keep it. */
export function counterWord(name: string, count: number): string {
  return name === 'ticket' && count !== 1 ? 'tickets' : name
}

/** The chips of the counters on `player`, in the order the view lists the kinds; a kind with a count of 0 is left out. */
export function playerCounterChips(player: Pick<PlayerView, 'counters'>): PlayerCounterChip[] {
  return (player.counters ?? [])
    .filter(([, count]) => count > 0)
    .map(([kind, count]) => {
      const key = counterName(kind)
      return {
        key,
        icon: isIconKind(key) ? key : null,
        short: key.slice(0, 1).toUpperCase() + key.slice(1, 4),
        count,
        words: playerCounterWords(key, count),
      }
    })
}

/** What a chip says aloud and in its tooltip: "Bo: 3 rad counters". */
export function playerCounterLabel(owner: string, chip: PlayerCounterChip): string {
  return `${owner}: ${chip.words}`
}

/** What a kind of counter does to its player by the rules of the game. */
const DOES: Readonly<Record<string, string>> = {
  rad: 'At their first main phase they mill that many cards. For each nonland card milled they lose 1 life and one rad counter.',
  energy: 'They pay for what their cards ask in energy.',
}

/** That sentence, where the rules give the kind one. */
export function counterLines(key: string): readonly string[] {
  const does = DOES[key]
  return does === undefined ? [] : [does]
}

/** How far poison has a seat: the counters that count for its loss, the number that ends it and how near that is. */
export interface PoisonFacts {
  count: number
  limit: number
  level: DamageLevel
  /** The team loses together: its counters are summed. */
  team: boolean
}

/** The poison of `seat` against what makes it lose: ten, fifteen shared by a Two-Headed Giant team, or the table's own rule. */
export function poisonFacts(
  view: Pick<StateView, 'players' | 'house_rules'> | null | undefined,
  seat: PlayerId,
): PoisonFacts {
  const teams = view?.house_rules?.teams
  const team = teams?.mode === 'two_headed_giant'
  const seats = team ? [seat, ...teammates(teams, seat)] : [seat]
  const count = (view?.players ?? [])
    .filter((player) => seats.includes(player.seat))
    .flatMap((player) => player.counters ?? [])
    .reduce((sum, [kind, held]) => (kind === 'poison' ? sum + held : sum), 0)
  const limit = view?.house_rules?.poison_threshold ?? (team ? 15 : 10)
  return { count, limit, level: damageLevel(count, limit), team }
}

/** What poison does at this table: "A player with 10 or more loses the game." */
export function poisonLine({ limit, team, count }: PoisonFacts): string {
  return team
    ? `A team with ${limit} or more loses the game. This team has ${count}.`
    : `A player with ${limit} or more loses the game.`
}
