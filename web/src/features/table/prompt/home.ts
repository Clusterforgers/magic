/**
 * Where a decision is answered (`docs/ui-design.md`, Decisions): its home (the Stack panel, the controls dock or a
 * phone's bar) and where its detail stands in that home. Pure: `useDecisionHome` joins it with the table.
 */
import type { ObjectId } from '@/protocol/generated'
import type { SideKind } from '../layout'
import type { SideTab } from '../sideCounts'

/** The box that holds a decision's question and answers; `card`: a box at the card that asks (`cardBox.ts`). */
export type Home = 'panel' | 'dock' | 'bar' | 'card'

/** Where a decision's detail stands: beside the question, a list under it, a window over the table, a phone's sheet. */
export type DetailPlace = 'inline' | 'list' | 'window' | 'sheet'

/** What the side area shows, as far as a home depends on it. */
export interface SideView {
  kind: SideKind
  /** The panel is up: always in a column, on request in a rail or a sheet. */
  open: boolean
  tab: SideTab
}

/** What a home depends on of the table's plan. */
export interface HomePlan {
  /** A narrow window (XS): everything is answered in the bar under the hand. */
  phone: boolean
}

/** The game's questions: answered in the dock (the bar on a phone) whatever the side area shows. */
const ASKED_BY_GAME: ReadonlySet<string> = new Set([
  'Priority',
  'Mulligan',
  'BottomCards',
  'Discard',
  'DeclareAttackers',
  'DeclareBlockers',
  'R509BlockPiles',
  'P170aAssignSectors',
])

/** Short details that stand beside the question in every home. */
const INLINE: ReadonlySet<string> = new Set(['YesNo', 'ChooseNumber', 'Loop', 'R706ChooseDice'])

/** Details that are a list one column wide in the panel and a window elsewhere. */
const LIST: ReadonlySet<string> = new Set([
  'ChooseMode',
  'ChooseCosts',
  'OrderTriggers',
  'DivideAmount',
  'RemoveCounters',
  'AssignDamage',
  'Scry',
  'OrderCards',
  'ChooseReplacement',
  'ChooseName',
])

/** Up to this many options stand as buttons beside the question; more are a list. */
export const INLINE_OPTIONS = 4

/** How many options stand as buttons beside the question in `home`; more are a list. */
export function inlineOptions(home: Home | null): number {
  // At the card every option is a line of its own; a phone's bar has room for its question and one row of answers.
  return home === 'card' || home === 'bar' ? 0 : INLINE_OPTIONS
}

/** Up to this many cards a choice is made on the table even where a board has to scroll. */
export const WINDOW_FROM = 12

/**
 * The cards of a choice that stand in a window of pictures: the ones the table does not draw (`away`); past
 * `WINDOW_FROM` none while the table shows every one at once (`inSight`), else all of them, so there is one place to look.
 * A window that `covers` the boards (a phone's) holds all of the cards or none.
 */
export function windowCards(
  ids: readonly ObjectId[],
  away: readonly ObjectId[],
  inSight: boolean,
  covers = false,
): readonly ObjectId[] {
  if (covers && away.length > 0) return ids
  if (ids.length <= WINDOW_FROM) return away
  return inSight ? [] : ids
}

/** The decisions answered by pressing the table: everything else on it dims while they wait. */
const BOARD_CHOICES: ReadonlySet<string> = new Set([
  'ChooseTargets',
  'ChooseCards',
  'PayMana',
  'DeclareAttackers',
  'DeclareBlockers',
  'AssignDamage',
])

/** Whether a card asks a decision of this kind (a spell, an ability, a trigger); the game asks the rest. */
export function askedByCard(kind: string): boolean {
  return kind !== '' && !ASKED_BY_GAME.has(kind)
}

/**
 * The home of a decision of `kind`: a phone's bar; the dock for the game's questions; the panel for a card's question
 * while the side panel is up on its Stack tab, else the dock.
 */
export function decisionHome(kind: string, side: SideView | null, plan: HomePlan): Home {
  if (plan.phone) return 'bar'
  if (!askedByCard(kind) || side === null) return 'dock'
  return side.open && side.tab === 'stack' ? 'panel' : 'dock'
}

/**
 * Where the detail of a decision of `kind` stands in `home`, for `count` things to choose among (options, cards),
 * `offTable` when the cards are not on the table (a graveyard, a library, revealed cards), `inSight` when the table
 * shows every one of them at once.
 */
export function detailPlace(
  kind: string,
  home: Home,
  count: number,
  offTable = false,
  inSight = false,
): DetailPlace {
  if (home === 'card') return 'inline'
  if (kind === 'PayMana') return home === 'bar' ? 'sheet' : home === 'panel' ? 'list' : 'inline'
  if (kind === 'ChooseTargets' || kind === 'ChooseCards' || kind === 'Discard' || kind === 'BottomCards') {
    return offTable || (count > WINDOW_FROM && !inSight) ? 'window' : 'inline'
  }
  if (kind === 'ChooseNumber' && home === 'bar') return 'window'
  if (INLINE.has(kind) || !askedByCard(kind)) return 'inline'
  if (kind === 'ChooseOption')
    return count <= inlineOptions(home) ? 'inline' : home === 'panel' ? 'list' : 'window'
  if (LIST.has(kind)) return home === 'panel' ? 'list' : 'window'
  return 'inline'
}

/** Whether a decision of `kind` is answered by pressing the table (`offTable`: its cards are in a window instead). */
export function isBoardChoice(kind: string, offTable = false): boolean {
  return BOARD_CHOICES.has(kind) && !(kind === 'ChooseCards' && offTable)
}

/** Whether the answers of a question of `kind` stand in the dock while the panel is its home: a payment's, one press on from the table. */
export const answersInDock = (kind: string): boolean => kind === 'PayMana'

/** Whether a choice of targets is answered by the press itself: exactly one target, or up to one. */
export function answersOnPress(options: { min: number; max: number }): boolean {
  return options.max === 1
}

/**
 * Whether the pick that makes `chosen` picks answers a choice of several of a spell or ability being announced: the
 * number is exact or full, and the choice can be taken back (`can_cancel`), so nothing is lost by a wrong press. Any
 * other choice of several waits for Confirm. `offered`: how many there are to pick from.
 */
export function answersWhenFull(
  options: { min: number; max: number; can_cancel?: boolean },
  chosen: number,
  offered: number,
): boolean {
  const { min, max } = options
  if (options.can_cancel !== true || chosen === 0) return false
  // "Any number" has no full: picking the last one there is says nothing about being done.
  return chosen === max && (min === max || max < offered)
}

/** Whether a choice of several is always answered by its last pick (`answersWhenFull`): an exact number that can be taken back needs no Confirm. */
export function lastPickAnswers(options: { min: number; max: number; can_cancel?: boolean }): boolean {
  return options.can_cancel === true && options.min === options.max && options.max > 0
}

/** Up to this many numbers of an announcement stand as buttons that answer; more keep the field. */
export const NUMBER_BUTTONS = 12
