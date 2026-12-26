/** The words of the stats page: numbers a game, what a record says, and the line from a real game on a card. */
import { gamesText } from '@/features/games/format'
import type { Color, MomentKind, RecordKey, StatsCard, StatsRecord } from '@/protocol/generated'

/** A number a game as people say it: whole from ten on, else with one decimal. */
export function rateText(rate: number): string {
  if (Math.abs(rate) >= 9.95) return String(Math.round(rate))
  const short = rate.toFixed(1)
  return short.endsWith('.0') ? short.slice(0, -2) : short
}

/** "2 of 3 games": never a percentage. */
export const ofGames = (wins: number, games: number): string => `${wins} of ${gamesText(games)}`

const LETTER: Record<Color, string> = { White: 'W', Blue: 'U', Black: 'B', Red: 'R', Green: 'G' }

/** The colour letters of a deck, such as "WU". */
export const lettersOf = (colors: readonly Color[]): string => colors.map((color) => LETTER[color]).join('')

const from = (card: StatsCard | undefined): string => (card === undefined ? '' : ` with ${card.name}`)
const count = (value: number, one: string, many: string): string => `${value} ${value === 1 ? one : many}`

/** What a record is called, its number in words, and the same as a line about its holder. */
interface RecordWords {
  title: string
  text: (value: number) => string
  line: (value: number, card?: StatsCard) => string
  /** The record belongs to a table, not to one player. */
  table?: boolean
}

/** The words of every record. */
export const RECORDS: Record<RecordKey, RecordWords> = {
  biggest_hit: {
    title: 'Biggest hit',
    text: (value) => `${value} damage`,
    line: (value, card) => `Once hit for ${value}${from(card)}.`,
  },
  most_damage: {
    title: 'Most damage in a game',
    text: (value) => `${value} damage`,
    line: (value) => `Dealt ${value} damage in one game.`,
  },
  fastest_win: {
    title: 'Fastest win',
    text: (value) => `in ${count(value, 'turn', 'turns')}`,
    line: (value) => `Won a game in ${count(value, 'turn', 'turns')}.`,
  },
  longest_game: {
    title: 'Longest game',
    text: (value) => count(value, 'turn', 'turns'),
    line: (value) => `Sat through a game of ${count(value, 'turn', 'turns')}.`,
    table: true,
  },
  lowest_life_won: {
    title: 'Closest call',
    text: (value) => `down to ${value} life, and still won`,
    line: (value) => `Fell to ${value} life and still won.`,
  },
  most_knock_outs: {
    title: 'Most players taken out',
    text: (value) => `${value} in one game`,
    line: (value) => `Took out ${count(value, 'player', 'players')} in one game.`,
  },
  most_creatures: {
    title: 'Biggest crowd',
    text: (value) => `${count(value, 'creature', 'creatures')} at once`,
    line: (value) => `Had ${count(value, 'creature', 'creatures')} at once.`,
  },
  most_tokens: {
    title: 'Most tokens',
    text: (value) => `${value} in one game`,
    line: (value) => `Made ${count(value, 'token', 'tokens')} in one game.`,
  },
  most_extra_cards: {
    title: 'Most extra cards',
    text: (value) => `${value} drawn in one game`,
    line: (value) => `Drew ${count(value, 'extra card', 'extra cards')} in one game.`,
  },
  most_life_gained: {
    title: 'Most life gained',
    text: (value) => `${value} in one game`,
    line: (value) => `Gained ${value} life in one game.`,
  },
  most_spells: {
    title: 'Most spells',
    text: (value) => `${value} in one game`,
    line: (value) => `Cast ${count(value, 'spell', 'spells')} in one game.`,
  },
  most_mana: {
    title: 'Most mana spent',
    text: (value) => `${value} in one game`,
    line: (value) => `Spent ${value} mana in one game.`,
  },
  most_counterspells: {
    title: 'Most spells countered',
    text: (value) => `${value} in one game`,
    line: (value) => `Said no to ${count(value, 'spell', 'spells')} in one game.`,
  },
  most_creatures_killed: {
    title: 'Most creatures killed',
    text: (value) => `${value} in one game`,
    line: (value) => `Killed ${count(value, 'creature', 'creatures')} in one game.`,
  },
  win_streak: {
    title: 'Longest run',
    text: (value) => `${count(value, 'win', 'wins')} in a row`,
    line: (value) => `Won ${count(value, 'game', 'games')} in a row.`,
  },
}

/** A winner whose life never fell to this had no close call. */
const CLOSE_CALL = 10

/** True for a record worth telling: one this page has words for (a newer server may send others), and a call that was close. */
export const isKnownRecord = (record: StatsRecord): boolean =>
  Object.hasOwn(RECORDS, record.key) && (record.key !== 'lowest_life_won' || record.value <= CLOSE_CALL)

/** "21 damage with Cultivate". */
export const recordText = (record: StatsRecord): string =>
  `${RECORDS[record.key].text(record.value)}${from(record.card)}`

/** The records a moment of the replay tells of. */
const MOMENTS: Partial<Record<RecordKey, MomentKind>> = {
  biggest_hit: 'BigHit',
  fastest_win: 'End',
  lowest_life_won: 'CloseCall',
  most_knock_outs: 'Knockout',
}

/** Where the replay of a record's game opens (`features/replay/place.ts`): at the moment it was made, else at the start. */
export function momentOf({ key, holder }: Pick<StatsRecord, 'key' | 'holder'>): {
  moment?: MomentKind
  by?: string
} {
  const moment = MOMENTS[key]
  return moment === undefined ? {} : { moment, by: holder }
}
