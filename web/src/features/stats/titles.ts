/** The title of each player: the way to play in which they differ most from the others (docs/player-stats.md, Titles). */
import type { PlayerStats, RecordKey, StatKey, StyleKey } from '@/protocol/generated'
import { figureOf, perGame } from './model'
import type { Friend } from './model'
import { isKnownRecord, rateText, RECORDS } from './words'

/** Games at the others' average mixed into a player's own, so that a few games stay near the middle. */
export const LEAN = 5
/** How many times the others' number makes a habit stand out. */
export const STANDS_OUT = 1.15
/** The least the others are taken to do, so that a thing nobody else does gives no endless number. */
const FLOOR = 0.1
/** The least of a thing a player must have done in all. */
const LEAST = 4
/** How far a style must stand from its middle, and how sure it must be, to give a title. */
const STYLE_AT = 30
const STYLE_SURE = 50

/** A title and what gives it: more of one counted thing than the others do. */
interface FigureRule {
  id: string
  title: string
  key: StatKey
  /** What the number counts, after "4.2". */
  unit: string
  /** The player's own best that goes with it. */
  record?: RecordKey
}

/** A title given by one end of a style. */
interface StyleRule {
  id: string
  title: string
  style: StyleKey
  /** 1 for the end at 100, -1 for the one at -100. */
  end: 1 | -1
  why: string
}

/** Every title a counted thing gives. None is about winning, losing or being weak. */
export const FIGURE_TITLES: readonly FigureRule[] = [
  { id: 'raider', title: 'Restless Raider', key: 'attacks', unit: 'attackers a game', record: 'most_damage' },
  {
    id: 'hitter',
    title: 'Heavy Hitter',
    key: 'biggest_hit',
    unit: 'damage in the biggest hit of a game',
    record: 'biggest_hit',
  },
  { id: 'planner', title: 'Patient Planner', key: 'attacks_left', unit: 'creatures kept home a game' },
  { id: 'wall', title: 'Gatekeeper', key: 'blocks', unit: 'blocks a game' },
  {
    id: 'crowd',
    title: 'Beast Keeper',
    key: 'creature_spells',
    unit: 'creature spells a game',
    record: 'most_creatures',
  },
  { id: 'hoarder', title: 'Token Hoarder', key: 'tokens', unit: 'tokens a game', record: 'most_tokens' },
  {
    id: 'instant',
    title: 'Quick on the Draw',
    key: 'instant_spells',
    unit: 'instants a game',
    record: 'most_spells',
  },
  {
    id: 'sorcery',
    title: 'Spell Slinger',
    key: 'sorcery_spells',
    unit: 'sorceries a game',
    record: 'most_spells',
  },
  { id: 'gadget', title: 'Gadget Collector', key: 'artifact_spells', unit: 'artifacts cast a game' },
  { id: 'enchanter', title: 'Head Enchanter', key: 'enchantment_spells', unit: 'enchantments cast a game' },
  {
    id: 'no',
    title: 'Always Says No',
    key: 'counterspells',
    unit: 'spells countered a game',
    record: 'most_counterspells',
  },
  {
    id: 'cleaner',
    title: 'Tidy-Up Crew',
    key: 'removal',
    unit: 'cards of others removed a game',
    record: 'most_creatures_killed',
  },
  {
    id: 'reader',
    title: 'Full Grip',
    key: 'extra_cards',
    unit: 'extra cards a game',
    record: 'most_extra_cards',
  },
  {
    id: 'healer',
    title: 'Nine Lives',
    key: 'life_gained',
    unit: 'life gained a game',
    record: 'most_life_gained',
  },
  { id: 'loyal', title: 'Commander’s Friend', key: 'commander_casts', unit: 'commander casts a game' },
  { id: 'opener', title: 'Picky Opener', key: 'mulligans', unit: 'mulligans a game' },
]

/** The titles a style gives. */
export const STYLE_TITLES: readonly StyleRule[] = [
  {
    id: 'grudge',
    title: 'Never Forgets',
    style: 'focus',
    end: 1,
    why: 'Picks one opponent and stays on them.',
  },
  {
    id: 'fair',
    title: 'Something for Everybody',
    style: 'focus',
    end: -1,
    why: 'Shares the attacks out evenly.',
  },
  {
    id: 'early',
    title: 'Early Bird',
    style: 'pace',
    end: 1,
    why: 'Starts hitting before the others have set up.',
  },
  {
    id: 'late',
    title: 'Late Bloomer',
    style: 'pace',
    end: -1,
    why: 'Takes their time before the first hit.',
  },
]

/** A player's title with what gave it. */
export interface Title {
  id: string
  title: string
  /** "14 tokens a game. The others average 3.4.", or why there is no title yet. */
  why: string
  record?: RecordKey
}

/** "14 tokens a game. The others average 3.4.": a number beside what everybody else comes to. */
export const besideOthers = (own: number, unit: string, others: number | undefined): string =>
  `${rateText(own)} ${unit}.${others === undefined ? '' : ` The others average ${rateText(others)}.`}`

/** How much more of a thing a player does than the others, in doublings (1 is twice as much), with `LEAN` mixed in. */
export function lead(stats: PlayerStats, key: StatKey): number {
  const figure = figureOf(stats, key)
  if (figure === undefined || figure.others === undefined || figure.total < LEAST) return 0
  const others = Math.max(figure.others, FLOOR)
  return Math.log2((figure.total + LEAN * others) / (figure.games + LEAN) / others)
}

interface Claim {
  user: string
  strength: number
  title: Title
}

function claimsOf({ user, stats }: Friend): Claim[] {
  const counted = FIGURE_TITLES.map((rule): Claim => {
    const figure = figureOf(stats, rule.key)
    const why = figure === undefined ? '' : besideOthers(perGame(figure), rule.unit, figure.others)
    return { user, strength: lead(stats, rule.key), title: { ...rule, why } }
  }).filter((claim) => claim.strength >= Math.log2(STANDS_OUT))
  const styled = STYLE_TITLES.flatMap((rule): Claim[] => {
    const axis = stats.style.axes.find((one) => one.key === rule.style)
    if (axis === undefined || axis.sure < STYLE_SURE || axis.value * rule.end < STYLE_AT) return []
    return [{ user, strength: Math.abs(axis.value) / 100, title: rule }]
  })
  return [...counted, ...styled]
}

/**
 * A title for every player. The strongest difference in the circle takes its title first and no title is given twice, so
 * two friends share none but "Bit of Everything" and "New at the Table".
 */
export function titlesOf(friends: readonly Friend[]): ReadonlyMap<string, Title> {
  const given = new Map<string, Title>()
  const taken = new Set<string>()
  const settled = friends.filter(({ stats }) => stats.games >= stats.style.needed)
  const claims = settled
    .flatMap(claimsOf)
    .toSorted((a, b) => b.strength - a.strength || a.user.localeCompare(b.user))
  for (const { user, title } of claims) {
    if (given.has(user) || taken.has(title.id)) continue
    taken.add(title.id)
    given.set(user, title)
  }
  for (const { user, you, stats } of friends) {
    if (given.has(user)) continue
    const missing = stats.style.needed - stats.games
    given.set(
      user,
      missing > 0
        ? {
            id: 'new',
            title: 'New at the Table',
            why: `After ${missing} more ${missing === 1 ? 'game' : 'games'} this says how ${you ? 'you play' : `${user} plays`}.`,
          }
        : {
            id: 'everything',
            title: 'Bit of Everything',
            why: 'A little of all, and nothing much more than the others.',
          },
    )
  }
  return given
}

const LINES: readonly RecordKey[] = ['biggest_hit', 'most_creatures', 'most_spells', 'most_extra_cards']

/** A line from a real game for a player's card: the best that goes with their title, else their biggest hit. */
export function flavourOf(stats: PlayerStats, title: Title): string | null {
  const keys = title.record === undefined ? LINES : [title.record, ...LINES]
  for (const key of keys) {
    const record = stats.records.find((one) => one.key === key && isKnownRecord(one) && one.value >= 3)
    if (record !== undefined) return RECORDS[key].line(record.value, record.card)
  }
  return null
}
