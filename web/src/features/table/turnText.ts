/** Words for where the game is: the turn banner, who has priority, what the game waits for, and mulligan progress. */
import { STEP_LABEL } from './stepLabel'
import type { PlayState } from '@/play/store'
import type { DecisionKind, MulliganStatus, PlayerId, PriorityView, Stage, Step } from '@/protocol/generated'

type Names = (seat: PlayerId) => string

export { STEP_LABEL }

/** The name of a decision kind, which the wire spells as the one key of an object. */
export type DecisionName = DecisionKind extends infer Kind
  ? Kind extends unknown
    ? keyof Kind
    : never
  : never

/** What each decision is called in the interface. */
export const DECISION_LABEL: Record<DecisionName, string> = {
  Mulligan: 'Mulligan',
  BottomCards: 'Put cards on the bottom',
  Priority: 'Priority',
  PayMana: 'Pay mana',
  DeclareAttackers: 'Declare attackers',
  DeclareBlockers: 'Declare blockers',
  AssignDamage: 'Assign combat damage',
  Discard: 'Discard',
  ChooseTargets: 'Choose targets',
  ChooseMode: 'Choose modes',
  ChooseNumber: 'Choose a number',
  ChooseName: 'Name a card',
  DivideAmount: 'Divide the amount',
  RemoveCounters: 'Remove counters',
  ChooseCards: 'Choose cards',
  OrderCards: 'Put cards in order',
  Scry: 'Scry',
  YesNo: 'Yes or no',
  ChooseOption: 'Choose an option',
  ChooseCosts: 'Choose costs',
  OrderTriggers: 'Order triggers',
  ChooseReplacement: 'Choose which effect applies first',
  Loop: 'Repeat a loop',
  R706ChooseDice: 'Choose dice',
  R509BlockPiles: 'Divide blockers into piles',
  P170aAssignSectors: 'Assign sectors',
}

/** The name of a decision kind; a new kind stops compiling here until it is named. A kind a newer server sends is `Unknown`. */
export function decisionName(kind: DecisionKind): DecisionName | 'Unknown' {
  if ('Mulligan' in kind) return 'Mulligan'
  if ('BottomCards' in kind) return 'BottomCards'
  if ('Priority' in kind) return 'Priority'
  if ('PayMana' in kind) return 'PayMana'
  if ('DeclareAttackers' in kind) return 'DeclareAttackers'
  if ('DeclareBlockers' in kind) return 'DeclareBlockers'
  if ('AssignDamage' in kind) return 'AssignDamage'
  if ('ChooseTargets' in kind) return 'ChooseTargets'
  if ('ChooseMode' in kind) return 'ChooseMode'
  if ('ChooseNumber' in kind) return 'ChooseNumber'
  if ('ChooseName' in kind) return 'ChooseName'
  if ('DivideAmount' in kind) return 'DivideAmount'
  if ('RemoveCounters' in kind) return 'RemoveCounters'
  if ('ChooseCards' in kind) return 'ChooseCards'
  if ('OrderCards' in kind) return 'OrderCards'
  if ('Scry' in kind) return 'Scry'
  if ('YesNo' in kind) return 'YesNo'
  if ('ChooseOption' in kind) return 'ChooseOption'
  if ('ChooseCosts' in kind) return 'ChooseCosts'
  if ('OrderTriggers' in kind) return 'OrderTriggers'
  if ('ChooseReplacement' in kind) return 'ChooseReplacement'
  if ('Loop' in kind) return 'Loop'
  if ('R706ChooseDice' in kind) return 'R706ChooseDice'
  if ('R509BlockPiles' in kind) return 'R509BlockPiles'
  if ('P170aAssignSectors' in kind) return 'P170aAssignSectors'
  if ('Discard' in kind) return 'Discard'
  void (kind satisfies never)
  return 'Unknown'
}

/** The inputs of the turn banner. */
export interface BannerInput {
  stage: Stage
  /** The turn number, from 1: every turn of every seat counts, extra turns too. */
  turn: number
  /** The round, from 1: it counts up once every seat (every team in Two-Headed Giant) has had a turn. */
  round: number
  active: PlayerId
  step: Step
  /** The turn goes on without its active player, who has left the game. */
  left?: boolean
  /** The player who controls the active player this turn (CR 722); absent while the active player controls themselves. */
  controlledBy?: PlayerId
  /** In Two-Headed Giant, the active player's teammate, who shares the turn (CR 805.3). */
  teammate?: PlayerId
  /** Under shared team turns, the seats of the party whose turn it is; empty or absent for any other turn. */
  party?: readonly PlayerId[]
}

/** "Alice left": the words for the seat a turn belongs to after it left the game. */
function leftWords(seat: PlayerId, name: Names): string {
  return `${name(seat)} left`
}

/** "Round 3 · Alice · Declare attackers", or what the game is doing before and after its turns. */
export function bannerText(input: BannerInput, name: Names): string {
  switch (input.stage) {
    case 'PreGame':
      return 'Setting up the game'
    case 'Mulligan':
      return 'Opening hands'
    case 'Finished':
      return 'The game is over'
    case 'Turns':
      return `Round ${input.round} · ${input.left === true ? leftWords(input.active, name) : name(input.active)} · ${STEP_LABEL[input.step]}`
  }
}

/** Whose turn it is for every cue that names it, the badge and the banner alike, and whether it is the viewer's too. */
export function whoseTurn(
  { active, teammate, party = [] }: Pick<BannerInput, 'active' | 'teammate' | 'party'>,
  viewer: PlayerId | null,
  name: Names,
): { who: string; yours: boolean } {
  const yours = viewer !== null && (active === viewer || teammate === viewer || party.includes(viewer))
  if (party.length > 0) return { who: yours ? "Your party's turn" : "The party's turn", yours }
  const owners = teammate === undefined ? name(active) : `${name(active)} & ${name(teammate)}`
  return { who: yours ? 'Your turn' : `${owners}'s turn`, yours }
}

/**
 * The words of the turn badge in the top bar: "Your turn · Round 3 · Precombat main", "Bo's turn · Round 3 · Declare blockers"
 * ("Bo & Cy's turn" for a Two-Headed Giant team, "Your turn" for both its players; "Your party's turn" and "The
 * party's turn" for a party sharing its turn), or what the game is doing before and after its turns. `viewer` is this
 * client's seat.
 */
export function badgeText(input: BannerInput, viewer: PlayerId | null, name: Names): string {
  if (input.stage !== 'Turns') return bannerText(input, name)
  if (input.left === true)
    return `${leftWords(input.active, name)} · Round ${input.round} · ${STEP_LABEL[input.step]}`
  return `${whoseTurn(input, viewer, name).who}${controlWords(input, viewer, name)} · Round ${input.round} · ${STEP_LABEL[input.step]}`
}

/**
 * The strip's line in a replay, where nobody is waited for: whose turn it is and its step, "Bo's turn · Declare
 * blockers", in the third person from any seat, or what the game is doing before and after its turns ("Opening hands").
 */
export function replayLine(input: BannerInput, name: Names): string {
  if (input.stage !== 'Turns') return bannerText(input, name)
  return `${badgeParts(badgeText(input, null, name)).who} · ${STEP_LABEL[input.step]}`
}

/** The badge's words split into whose turn it is, which never shrinks, and the rest (" · Round 3 · Combat"), which may. */
export function badgeParts(text: string): { who: string; rest: string } {
  const at = text.indexOf(' · ')
  return at < 0 ? { who: text, rest: '' } : { who: text.slice(0, at), rest: text.slice(at) }
}

/**
 * The pieces of the badge's rest (" · Round 3", " · Precombat main") that stand whole in `room` px, by place. The round
 * goes first, then the step, then who controls whom, so the label never ends in half a word; `widths` are the pieces'.
 */
export function piecesThatFit(pieces: readonly string[], widths: readonly number[], room: number): boolean[] {
  const kept = pieces.map(() => true)
  const taken = (): number => widths.reduce((sum, width, at) => sum + (kept[at] === true ? width : 0), 0)
  const round = pieces.findIndex((piece) => /^ · Round \d/.test(piece))
  const goes = [...(round < 0 ? [] : [round]), ...pieces.map((_, at) => at).toReversed()]
  for (const at of goes) {
    if (taken() <= room) break
    kept[at] = false
  }
  return kept
}

/** The badge's rest cut before each " · ", every piece with its own dot. */
export function restPieces(rest: string): string[] {
  return rest.split(/(?= · )/).filter((piece) => piece !== '')
}

/** The tooltip of the turn badge: "Turn 5", the count of every turn taken, which the round in its words leaves out. */
export function badgeTitle(input: BannerInput): string | undefined {
  return input.stage === 'Turns' ? `Turn ${input.turn}` : undefined
}

/** " · you control them", " · Bo controls you", " · Bo controls them": who controls the active player (CR 722). */
function controlWords(input: BannerInput, viewer: PlayerId | null, name: Names): string {
  const by = input.controlledBy
  if (by === undefined) return ''
  if (by === viewer) return ' · you control them'
  return ` · ${name(by)} controls ${input.active === viewer ? 'you' : 'them'}`
}

/** The seats that hold priority now: the holder, then the teammates who hold their team's priority with them (CR 805.5). */
export function priorityHolders(priority: PriorityView): PlayerId[] {
  return [priority.holder, ...(priority.team ?? [])]
}

/** Who has priority (a whole team where teams share it) and how many have passed it on. */
export function priorityText(priority: PriorityView | null, stage: Stage, name: Names): string {
  if (priority === null) return stage === 'Turns' ? 'Nobody has priority' : ''
  const passed = priority.passed.length
  const holders = priorityHolders(priority)
  const who = holders.map(name).join(' & ')
  return `${who} ${holders.length === 1 ? 'has' : 'have'} priority${passed === 0 ? '' : ` · ${passed} passed`}`
}

/** Opening-hand progress of one seat. */
export function describeMulligan(status: MulliganStatus, mulligans: number): string {
  const taken = mulligans === 0 ? '' : ` · ${mulligans} ${mulligans === 1 ? 'mulligan' : 'mulligans'}`
  if (typeof status !== 'string') {
    return `Putting ${status.Bottoming} ${status.Bottoming === 1 ? 'card' : 'cards'} on the bottom${taken}`
  }
  switch (status) {
    case 'NeedsHand':
      return `Waiting for a new hand${taken}`
    case 'Deciding':
      return `Deciding whether to keep${taken}`
    case 'Mulliganing':
      return `Mulligan taken, waiting for the table${taken}`
    case 'Opening':
      return `Choosing cards to begin on the battlefield${taken}`
    case 'Scrying':
      return `Looking at the top card of their library${taken}`
    case 'Kept':
      return `Kept their hand${taken}`
  }
}

/**
 * What a seat is doing in the opening hands, in a few words for the line that lists every seat: "deciding",
 * "kept", "deciding · 1 mulligan taken", or "decides after Team 1" while a team that shares its turns waits for the
 * team ahead (`after`). Only what the table view says publicly: the status and the mulligans taken.
 */
export function describeOpening(
  status: MulliganStatus,
  mulligans: number,
  after: string | null = null,
): string {
  const taken = mulligans === 0 ? '' : ` · ${mulligans} ${mulligans === 1 ? 'mulligan' : 'mulligans'} taken`
  if (status === 'Deciding' && after !== null) return `decides after ${after}${taken}`
  if (typeof status !== 'string') return `kept, bottoming ${status.Bottoming}${taken}`
  switch (status) {
    case 'NeedsHand':
      return `getting a new hand${taken}`
    case 'Deciding':
      return `deciding${taken}`
    case 'Mulliganing':
      return `taking a mulligan${taken}`
    case 'Opening':
      return `choosing cards to begin on the battlefield${taken}`
    case 'Scrying':
      return `scrying${taken}`
    case 'Kept':
      return `kept${taken}`
  }
}

/**
 * What every seat does in the opening hands as one line: seats that do the same are named together ("Bo, Cy: deciding"),
 * and those that are not `done` come first.
 */
export function openingLine(seats: readonly { name: string; says: string; kind: string }[]): string {
  const groups = new Map<string, { names: string[]; done: boolean }>()
  for (const { name, says, kind } of seats) {
    const group = groups.get(says)
    if (group === undefined) groups.set(says, { names: [name], done: kind === 'done' })
    else group.names.push(name)
  }
  return [...groups]
    .sort(([, a], [, b]) => Number(a.done) - Number(b.done))
    .map(([says, { names }]) => `${names.join(', ')}: ${says}`)
    .join('   ')
}

/**
 * What the game is waiting for: this seat's own decision, other seats (with what they decide when the server said
 * and it is the same for each), or nothing in particular.
 */
export type Waiting =
  | { kind: 'you'; label: string }
  | { kind: 'others'; seats: PlayerId[]; what?: DecisionName }
  | { kind: 'idle'; label: string }

/** The label of a decision name; an unknown kind reads as a plain decision. */
function decisionLabel(name: DecisionName | 'Unknown'): string {
  return name === 'Unknown' ? 'A decision' : DECISION_LABEL[name]
}

/** What a seat the game waits for does, after "Waiting for Bob": "to choose targets". */
export const WAIT_PHRASE: Record<DecisionName, string> = {
  Mulligan: 'to keep or mulligan',
  BottomCards: 'to put cards on the bottom',
  Priority: 'to act or pass',
  PayMana: 'to pay mana',
  DeclareAttackers: 'to declare attackers',
  DeclareBlockers: 'to declare blockers',
  AssignDamage: 'to assign combat damage',
  Discard: 'to discard',
  ChooseTargets: 'to choose targets',
  ChooseMode: 'to choose modes',
  ChooseNumber: 'to choose a number',
  ChooseName: 'to name a card',
  DivideAmount: 'to divide an amount',
  RemoveCounters: 'to choose counters to remove',
  ChooseCards: 'to choose cards',
  OrderCards: 'to put cards in order',
  Scry: 'to scry',
  YesNo: 'to answer yes or no',
  ChooseOption: 'to choose an option',
  ChooseCosts: 'to choose costs',
  OrderTriggers: 'to order triggers',
  ChooseReplacement: 'to choose which effect applies first',
  Loop: 'to choose how many times a loop repeats',
  R706ChooseDice: 'to choose dice',
  R509BlockPiles: 'to divide blockers into piles',
  P170aAssignSectors: 'to assign sectors',
}

/** Whether `name` is a decision this page knows (a newer server may name one it does not). */
function isKnown(name: string): name is DecisionName {
  return Object.hasOwn(WAIT_PHRASE, name)
}

/**
 * Who the server says it waits for besides this seat; null while it said nothing. The seat's own decision comes as
 * `pending`, and a window the server passes for this seat is nobody's to wait for here.
 */
function fromServer(state: PlayState): Waiting | null {
  const { deciding, seat } = state
  if (deciding.length === 0) return null
  const others = deciding.filter((entry) => entry.seat !== seat)
  if (others.length === 0) return { kind: 'idle', label: 'Waiting for the game' }
  const seats = [...new Set(others.map((entry) => entry.seat))]
  const kinds = [...new Set(others.map((entry) => entry.kind))]
  const only = kinds.length === 1 ? kinds[0] : undefined
  return only !== undefined && isKnown(only)
    ? { kind: 'others', seats, what: only }
    : { kind: 'others', seats }
}

/**
 * What the game waits for now: this seat's pending decision, else whom the server says decides (`Deciding`), else a
 * reading of the table for a server that does not say.
 */
export function waitingOn(state: PlayState): Waiting {
  const { pending, view, seat } = state
  if (pending !== null) return { kind: 'you', label: decisionLabel(decisionName(pending.decision.kind)) }
  if (view === null) return { kind: 'idle', label: 'Waiting for the game' }
  if (view.stage === 'Finished' || view.result !== null) return { kind: 'idle', label: 'The game is over' }
  const told = fromServer(state)
  if (told !== null) return told
  const others = (seats: PlayerId[]): Waiting =>
    seats.length > 0 ? { kind: 'others', seats } : { kind: 'idle', label: 'Waiting for the game' }
  if (view.stage === 'Mulligan') {
    const deciding = view.players.filter(
      (player) =>
        player.lost === null &&
        (player.mulligan === 'Deciding' ||
          player.mulligan === 'Scrying' ||
          player.mulligan === 'Opening' ||
          typeof player.mulligan !== 'string'),
    )
    return others(deciding.map((player) => player.seat).filter((who) => who !== seat))
  }
  if (view.priority !== null) return others(priorityHolders(view.priority).filter((who) => who !== seat))
  if (
    view.turn.step === 'DeclareAttackers' &&
    !view.combat.attackers_declared &&
    view.turn.active_left !== true
  ) {
    return others(view.turn.active === seat ? [] : [view.turn.active])
  }
  return { kind: 'idle', label: 'Waiting for the game' }
}

/** The line under the banner: "Your decision: Priority", "Waiting for Bob to choose targets". */
export function waitingText(waiting: Waiting, name: Names): string {
  switch (waiting.kind) {
    case 'you':
      return `Your decision: ${waiting.label}`
    case 'idle':
      return waiting.label
    case 'others': {
      const what = waiting.what === undefined ? '' : ` ${WAIT_PHRASE[waiting.what]}`
      if (waiting.seats.length > 3) return `Waiting for ${waiting.seats.length} players${what}`
      const names = waiting.seats.map(name)
      const last = names.pop()
      return `Waiting for ${names.length === 0 ? last : `${names.join(', ')} and ${last}`}${what}`
    }
  }
}
