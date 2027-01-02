/** The zustand store of one game session: everything a game screen reads, and nothing it writes. */
import { createStore } from 'zustand/vanilla'
import type { StoreApi } from 'zustand/vanilla'
import type { ConnectionStatus } from '@/net/socket'
import type {
  Answer,
  AskingView,
  AutoChoices,
  AutoSkip,
  AutoYield,
  DecidingView,
  Decision,
  DecisionId,
  EventView,
  FullControlMode,
  GameResult,
  LobbySeat,
  LogHost,
  NumberOptions,
  ObjectId,
  GoBackOffer,
  GoBackRefusal,
  ObjectView,
  OpeningAdvice,
  PictureCard,
  PlayerId,
  SeatList,
  SeenCard,
  StateView,
  Stop,
  TakeBackOffer,
  TakeBackOutcome,
  TakeBackRefusal,
  Teams,
  WatcherView,
  YesNoOptions,
  YieldUntil,
} from '@/protocol/generated'
import type { ChatLine, ChatRefused, LineReactionMap } from './talk'
import type { DueLine } from './byHand'
import type { AwayTimes } from './awayClocks'
import { sameJson } from './view'
import { hostFromWire, hostsBefore } from './hosts'
import { namesToRemember, ownersToRemember, revealedViews } from './rememberNames'
import type { HostRef } from './hosts'
import type { PreviewState } from './preview'
import type { SinceTurn } from './sinceTurn'

/** How many of the most recent events `log` keeps. */
export const LOG_LIMIT = 500

/** Where the game is: `lobby` until a state arrives, `playing`, then `over` once the server says so. */
export type Phase = 'lobby' | 'playing' | 'over'

/** The decision waiting for this seat's answer; echo `id` in the answer. */
export interface PendingDecision {
  id: DecisionId
  decision: Decision
  /** Milliseconds the seat had when the server sent it, if the decision runs on a clock; see `PlayState.clock`. */
  deadlineMs?: number
  /** Milliseconds after the message arrived at which the countdown shows; absent when it shows at once. */
  showAfterMs?: number
  /** The spell or ability that asks, as the server sent it; absent for a decision none asks. */
  asking?: AskingView
  /** The options of the X that the targets asked for count, when the targets are asked in its place (`jointly.ts`). */
  counts?: NumberOptions
  /** The "you may" that the cards asked for stand for: choosing them is its yes (`jointly.ts`). */
  may?: YesNoOptions
}

/**
 * The response clock of the pending decision. When it runs out the server answers for the seat (a pass, or no
 * blocks) and the decision is gone; the session clears it at that moment, so a prompt is never left standing after
 * the server has moved on.
 */
export interface DecisionClock {
  /** The decision the clock belongs to. */
  id: DecisionId
  /** Milliseconds the seat had when the decision arrived (less than the server's full clock after a reconnect). */
  totalMs: number
  /** Milliseconds left at the last tick; the session ticks at every change of the whole seconds left. */
  leftMs: number
}

/** Who is at the table before the game starts, as the server last said it (`ServerMessage` `Lobby`). */
export interface LobbyRoster {
  /** Every seat in seat order: its name, whether a client is connected to it and whether it is ready. */
  seats: LobbySeat[]
  /** How many seats still have to press Ready. */
  needed: number
  /** The teams of the table; absent while every player plays alone. */
  teams?: Teams
}

/** One event of the game log with its position in the server's log. */
export interface LogEntry {
  seq: number
  event: EventView
  /** For an attach event: where the attachment hung before it (null: on nothing), from the view before its batch. */
  hostBefore?: HostRef | null
  /** The names of the cards the entry tells that the view no longer holds once they moved (a look, a put-back, a reveal). */
  names?: Readonly<Record<ObjectId, string>>
  /** For a manual move: the owner of the card moved, which the view no longer holds when it was a token. */
  owners?: Readonly<Record<ObjectId, PlayerId>>
  /** For a reveal: the cards as every seat saw them when shown, which the view may hold no longer (`EventBatch.shown`). */
  seen?: readonly ObjectView[]
}

/** Everything a game screen reads. Treat it as immutable: the session replaces what changes and nothing else. */
export interface PlayState {
  /** The connection; see `ConnectionStatus`. */
  status: ConnectionStatus
  /** Failed connection attempts in a row since the last Welcome; 0 while open. */
  attempt: number
  /** The seat this client plays, from the Welcome. */
  seat: PlayerId | null
  /** How many seats the table has. */
  seatCount: number | null
  /** What this seat may know of the game; null until a Snapshot or the first batch arrives. */
  view: StateView | null
  /** When the table of `view` arrived (`Date.now()`); a running turn time grows from it. Null until it is known. */
  viewAt: number | null
  /** The same objects as `view.objects`, by id; the values are the very same references. */
  objectsById: Readonly<Record<ObjectId, ObjectView>>
  /** The log position of `view`, which is the `from_seq` the next batch must have; null while there is no view. */
  seq: number | null
  /** The decision this seat must answer now, if any. */
  pending: PendingDecision | null
  /**
   * The answer this seat sent last, until the server's next word follows it (a batch, a decision, a snapshot or a
   * refusal) or the connection goes; the strip's working mark and the hand's leaving card read it.
   */
  answered: Answer | null
  /** The engine's forecast for the answer this seat is choosing, as of its latest preview; gone with the decision. */
  preview: PreviewState | null
  /** The clock of `pending` while it has one, counted down from the moment the decision arrived. */
  clock: DecisionClock | null
  /** The most recent events (at most `LOG_LIMIT`), oldest first. */
  log: readonly LogEntry[]
  /**
   * The names of objects the view no longer shows (a token that died, a card put away), by id, for the lines of `log`
   * that tell of them: from the snapshots' name tables and from the batches that took them from the view; at most
   * `LOG_NAMES_LIMIT`, the newest objects.
   */
  logNames: Readonly<Record<ObjectId, string>>
  /** The battlefield as this seat's last turn left it, while its turn asks what is new (`sinceTurn.ts`); null before that. */
  since: SinceTurn | null
  /** How many snapshots the session has applied: a state that jumped with one is no batch, whatever its log holds. */
  snapshots: number
  /** The most recent chat lines (at most `CHAT_LIMIT`), oldest first. */
  chat: readonly ChatLine[]
  /** The key to ask KLIPY for GIFs with; null when the server has none, and then nothing offers them. */
  gifKey: string | null
  /** The reactions to the lines, apart from them, so a reaction redraws its own line alone. */
  chatReactions: LineReactionMap
  /** The last line that called this page's person and has not been in sight since; null when none waits. */
  chatCalled: ChatLine | null
  /** This page's number as a watcher in the chat; null for a seat and before the server said. */
  chatSelf: number | null
  /** Why the last thing this page said was not taken; null once the next one goes out. */
  chatRefused: ChatRefused | null
  /** Lobby, playing or over. */
  phase: Phase
  /** The lobby roster the server pushed last; null before the first one, and again once the game has started. */
  lobby: LobbyRoster | null
  /** How the game ended, once it has. */
  result: GameResult | null
  /** The latest thing worth telling the player (a refused action, a lost seat), or null; clear it with `dismissNotice`. */
  notice: string | null
  /**
   * What the server is passing priority for this seat until (a yield), or null. The server's word: set by every
   * Welcome and every `Yielding` message, never by the page. While it is set the server sends no priority decision.
   */
  yielding: YieldUntil | null
  /**
   * The stops the server holds for this seat: steps at which it asks to be given priority, each with whether it
   * lasts (`keep` true) or goes once that step has passed (`keep` false). The server's word: set by every Welcome and
   * every `Stops` message, never by the page; each side and step is listed once, own side first.
   */
  stops: readonly Stop[]
  /**
   * The Full Control mode the server holds for this seat. The server's word: set by every Welcome and every
   * `FullControl` message, never by the page.
   */
  fullControl: FullControlMode
  /**
   * Whether the server holds this seat at its own end step until it ends the turn. The server's word: set by every
   * Welcome and every `EndTurnByHand` message, never by the page.
   */
  endTurnByHand: boolean
  /**
   * The decisions the server answers for this seat (triggers in the order they triggered, combat damage lethal in
   * order). The server's word: set by every Welcome and every `AutoChoices` message, never by the page.
   */
  autoChoices: AutoChoices
  /**
   * The abilities this seat lets resolve unasked for the rest of the game, keyed by their source's name and words. The
   * server's word: set by every Welcome and every `AutoYields` message, never by the page.
   */
  autoYields: AutoYield[]
  /**
   * The rules by which the server answers this seat's questions about its own triggers (an optional trigger's yes or no,
   * the order of triggers that go on together) for this game. The server's word: set by every Welcome and every
   * `AutoSkips` message, never by the page.
   */
  autoSkips: AutoSkip[]
  /**
   * The card in hand this seat clicked while the server passed for it (an instant or a flash card), or null: the
   * session asked for its next window and casts the card there if it is castable then.
   */
  castWhenAsked: ObjectId | null
  /**
   * The name of the card whose clauses this seat owes the table after a spell or ability of its own resolved
   * (`ObjectView.manual_owed`), so the server asks it at every priority window until it passes, or null: read from the
   * events as the server reads them (`byHand.ts`), since the server does not say so.
   */
  byHand: string | null
  /**
   * The by-hand lines of this seat's that came due (`ByHandDue`) since it last passed priority, which the Commands panel
   * lists under "To do by hand" until the seat passes or presses Done (`byHand.ts` `dueLinesAfter`).
   */
  dueLines: readonly DueLine[]
  /**
   * The seats that are away (`Presence`), by seat: milliseconds left before the game acts for each at the last whole
   * second, or null when it has no clock. Who is away is `PlayerView.connected`; this only adds the time.
   */
  away: AwayTimes
  /**
   * Who the game waits for and what each decides (`Deciding`), in the order the server asks them; empty while it
   * waits for nobody or before the first word.
   */
  deciding: DecidingView[]
  /** The cards whose pictures this viewer may load ahead (`DeckPictures`), as the server last told it; empty before. */
  deckPictures: PictureCard[]
  /** Each seat's deck as this viewer may look through it, with the tokens it can make (`DeckPictures.decks`). */
  deckLists: SeatList[]
  /** The lines of the deck lists of which everybody has seen a copy this game, with how many. */
  seenCards: SeenCard[]
  /** Who watches the game and from which side, as the server last told this page (`Spectators`); empty before any word. */
  watchers: readonly WatcherView[]
  /** Whether this seat keeps its hand from spectators (`HandHidden`). */
  handHidden: boolean
  /** For a spectator, the player beside whom they sit (`Watching`), or null on the table's side. */
  watchSide: PlayerId | null
  /**
   * The seat this page plays while it looks at the table as a spectator does, once its team is out; else null, and
   * `seat` is the page's own (`mySeat`).
   */
  heldSeat: PlayerId | null
  /** Whether this spectator may watch from the table's side only: their account holds or held a seat of the game. */
  tableOnly: boolean
  /** What this seat may ask the table to take back (`TakeBackOffer`), or null while nothing. */
  takeBackOffer: TakeBackOffer | null
  /** The take-back request the table is asked about, or null while none is open. */
  takeBackRequest: TakeBackRequest | null
  /** The last ending or refusal of a take-back, until it is dismissed or a new request opens. */
  takeBackNotice: TakeBackNotice | null
  /** The table holds a pass this seat gave before it had priority, which it may still take back (`PassHeld`). */
  passHeld: boolean
  /** The earlier step this seat may go back to (`GoBackOffer`), or null while none. */
  goBackOffer: GoBackOffer | null
  /** Why the seat's last `GoBack` was refused, until it is dismissed or the seat goes back. */
  goBackRefused: GoBackRefusal | null
  /** The go-back request the table is asked about (`GoBackAsked`), or null while none is open. */
  goBackRequest: GoBackRequest | null
  /** How the last go-back request ended (`GoBackEnded`), until it is dismissed or a new request opens. */
  goBackNotice: GoBackNotice | null
  /**
   * A move that takes the table long (`Working`): `Started` while it is worked on, `GaveUp` once it was taken back, until
   * that is dismissed; null otherwise.
   */
  working: 'Started' | 'GaveUp' | null
  /** The last advice each seat was given by a teammate on its opening hand (`Consulted`, CR 805.3a), by seat. */
  advice: Readonly<Record<PlayerId, ConsultNote>>
}

/** A teammate's advice on a seat's opening decision, with the mulligans the seat had taken when it came. */
export interface ConsultNote {
  from: PlayerId
  advice: OpeningAdvice
  mulligans: number
}

/** A request to the table: the seats still to answer and its clock. */
export interface TableRequest {
  waiting: readonly PlayerId[]
  /** Milliseconds left at `at` before silence counts as a decline. */
  deadlineMs: number
  /** When the request arrived (`Date.now()`). */
  at: number
}

/** An open take-back request (`TakeBackAsked`): what it undoes, the seats still to answer, and its clock. */
export interface TakeBackRequest extends TableRequest {
  offer: TakeBackOffer
}

/** An open go-back request (`GoBackAsked`): the step, who asks, the seats still to answer, and its clock. */
export interface GoBackRequest extends TableRequest {
  offer: GoBackOffer
}

/** How a go-back request ended (`GoBackEnded`). */
export interface GoBackNotice {
  offer: GoBackOffer
  outcome: TakeBackOutcome
}

/** The last word on a take-back: how a request ended (`TakeBackEnded`) or why the seat's own was refused. */
export type TakeBackNotice = { offer: TakeBackOffer; outcome: TakeBackOutcome } | { refused: TakeBackRefusal }

/** The store type: a vanilla zustand store; in React read it with `useStore(store, selector)` from `zustand`. */
export type PlayStore = StoreApi<PlayState>

/** The state of a session that has not connected yet. */
export function initialPlayState(): PlayState {
  return {
    status: 'idle',
    attempt: 0,
    seat: null,
    seatCount: null,
    view: null,
    viewAt: null,
    objectsById: {},
    seq: null,
    pending: null,
    answered: null,
    preview: null,
    clock: null,
    log: [],
    logNames: {},
    since: null,
    chat: [],
    chatSelf: null,
    chatCalled: null,
    chatReactions: new Map(),
    gifKey: null,
    chatRefused: null,
    snapshots: 0,
    phase: 'lobby',
    lobby: null,
    result: null,
    notice: null,
    yielding: null,
    stops: [],
    fullControl: 'Off',
    endTurnByHand: false,
    autoChoices: { order_triggers: false, assign_damage: false, smart_stops: false },
    autoYields: [],
    autoSkips: [],
    castWhenAsked: null,
    byHand: null,
    dueLines: [],
    away: {},
    deciding: [],
    deckPictures: [],
    deckLists: [],
    seenCards: [],
    watchers: [],
    handHidden: false,
    watchSide: null,
    heldSeat: null,
    tableOnly: false,
    takeBackOffer: null,
    takeBackRequest: null,
    takeBackNotice: null,
    passHeld: false,
    goBackOffer: null,
    goBackRefused: null,
    goBackRequest: null,
    goBackNotice: null,
    working: null,
    advice: {},
  }
}

/** A fresh store holding `initialPlayState()`. */
export function createPlayStore(): PlayStore {
  return createStore<PlayState>(() => initialPlayState())
}

/**
 * `log` with a batch's events added at the end, keeping only the newest `LOG_LIMIT`. With `before`, the objects as they
 * stood before the batch, an attach event also records where its attachment hung.
 */
export function appendLog(
  log: readonly LogEntry[],
  fromSeq: number,
  events: readonly EventView[],
  before?: Readonly<Record<ObjectId, ObjectView>>,
  after?: Readonly<Record<ObjectId, ObjectView>>,
  shown?: readonly ObjectView[],
): readonly LogEntry[] {
  if (events.length === 0) return log
  const hosts = before === undefined ? [] : hostsBefore(events, before)
  const added = events.map((event, index): LogEntry => {
    const hostBefore = hosts[index]
    const names = namesToRemember(event, before, after)
    const owners = ownersToRemember(event, before)
    const seen = revealedViews(event, before, after, shown)
    return {
      seq: fromSeq + index,
      event,
      ...(hostBefore === undefined ? {} : { hostBefore }),
      ...(names === undefined ? {} : { names }),
      ...(owners === undefined ? {} : { owners }),
      ...(seen === undefined ? {} : { seen }),
    }
  })
  return [...log, ...added].slice(-LOG_LIMIT)
}

/**
 * `log` after a snapshot at `seq` that brought `history`, the latest events of the game as this seat saw them (the
 * event at index `i` is at `seq - history.length + i`): what the page already holds of an event stays, since it knows
 * names and attachments the history cannot, and what it lacks or holds differently (a reload, a gap, a move undone while
 * the page was away) is filled in from the history, an attach event
 * with the host `hosts` (by index into the history) says it replaced. A `rewound` snapshot cut the log back: what the
 * page holds from the history's first position on is untrue, so the history replaces it.
 */
export function mergeHistory(
  log: readonly LogEntry[],
  seq: number,
  history: readonly EventView[] = [],
  hosts: readonly LogHost[] = [],
  rewound = false,
): readonly LogEntry[] {
  const start = seq - history.length
  const kept = dropLogFrom(log, rewound ? Math.max(0, start) : seq)
  if (history.length === 0 || start < 0) return kept
  const held = new Map(kept.map((entry) => [entry.seq, entry]))
  const before = new Map(hosts.map((host) => [host.at, hostFromWire(host)]))
  const rebuilt = history.map((event, index): LogEntry => {
    const was = before.get(index)
    const known = held.get(start + index)
    if (known !== undefined && sameJson(known.event, event)) return known
    return { seq: start + index, event, ...(was === undefined ? {} : { hostBefore: was }) }
  })
  return [...kept.filter((entry) => entry.seq < start), ...rebuilt].slice(-LOG_LIMIT)
}

/** `log` without the entries at or after `seq`, which a snapshot at `seq` makes untrue. */
export function dropLogFrom(log: readonly LogEntry[], seq: number): readonly LogEntry[] {
  return log.some((entry) => entry.seq >= seq) ? log.filter((entry) => entry.seq < seq) : log
}

/** The seat this page plays, also while a player who is out looks from another side. */
export const mySeat = (state: Pick<PlayState, 'seat' | 'heldSeat'>): PlayerId | null =>
  state.heldSeat ?? state.seat

/** The seat this page played in the game: null for a spectator, whichever side they sat on. */
export const playedSeat = (state: Pick<PlayState, 'seat' | 'heldSeat' | 'view'>): PlayerId | null =>
  state.heldSeat ?? (state.view?.spectator === true ? null : state.seat)
