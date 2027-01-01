/**
 * One seat's play session: owns a `GameSocket`, applies the client rule of docs/protocol.md to what it hears and
 * keeps the result in a zustand store. No React; a screen reads `store` and calls the actions.
 */
import { GameSocket } from '@/net/socket'
import type { GameSocketOptions, SocketEvent } from '@/net/socket'
import { browserTimers } from '@/net/timers'
import type {
  Answer,
  AutoChoices,
  AutoSkip,
  AutoYield,
  ChatGif,
  DecisionId,
  FullControlMode,
  ManualAction,
  ObjectId,
  OpeningAdvice,
  PlayerId,
  ServerMessage,
  Step,
  Stop,
  StopSide,
  YieldUntil,
  ChatWho,
} from '@/protocol/generated'
import { createManualLedger, isManualOf } from './manualLedger'
import type { ManualReply } from './manualLedger'
import { previewKey } from './preview'
import { canHoldStop } from './stops'
import {
  flowPrefs,
  onPrefsReplaced,
  saveAutoChoices,
  saveAutoYields,
  saveEndTurnByHand,
  saveFullControlHeld,
  sameStop,
  settingRequests,
  stopRequests,
  takesDefaultStops,
  welcomeRequests,
} from './flowPrefs'
import { mergeLogNames, rememberDeparted } from './rememberNames'
import { sinceAfter, sinceSnapshot } from './sinceTurn'
import { dueLinesAfter, dueLinesAtSnapshot, owesByHand } from './byHand'
import { appendLog, createPlayStore, mergeHistory, mySeat } from './store'
import { savedWatchSide, saveWatchSide } from './watchSide'
import type { PlayState, PlayStore } from './store'
import { applyBatch, batchEnd, fromFirstBatch, fromSnapshot, indexById, withBank, withPresence } from './view'
import {
  appendChat,
  callsSelf,
  lineOf,
  MAX_CHAT_CHARS,
  mergeRoom,
  missedCall,
  reactionsOf,
  withReactions,
} from './talk'
import { hearsPerson, talkPrefs } from './talkPrefs'
import type { TableReaction } from './talk'
import { createAwayClocks } from './awayClocks'
import { asAnswered, asShown } from './jointly'
import { mergeSeen } from '@/features/table/deckLists'
import { teamIsOut } from '@/features/table/selectors'
import { refusalNotice } from '@/features/table/whyWords'

/** What a session needs: which game and seat to join, and optionally fakes for sockets and timers in tests. */
/** What a session connects with; `savedPrefs: false` (a lesson) sends none of the saved table preferences. */
export type SessionDeps = Omit<GameSocketOptions, 'onEvent'> & { savedPrefs?: boolean }

/** A seat's connection and live state. An action returns true when its message went out or was queued under the rate limit. */
export interface Session {
  /** The live state; in React read it with `useStore(session.store, selector)`. */
  readonly store: PlayStore
  /** Starts connecting; safe to call twice (React StrictMode) and again after `replaced` or `stopped`. */
  connect(): void
  /** Closes the socket and stops retrying; the state stays as it is. */
  disconnect(): void
  /** Says this seat is ready to start; the game begins once every seat has. */
  ready(): boolean
  /** Takes `ready()` back; the server ignores it once the game has started. */
  notReady(): boolean
  /**
   * Answers the pending decision, once, with `same` for the equal triggers that wait behind it too; false when there is none or the
   * socket is not open.
   */
  answer(answer: Answer, same?: boolean): boolean
  /**
   * Asks the engine what combat damage would do if `answer` were given to the pending decision `decision`, without
   * giving it; the reply lands in `store.preview` (docs/protocol.md, Preview). Advice only: false when `decision` is
   * not the pending one, when the socket is not open and once the server has shown it does not know previews.
   */
  preview(decision: DecisionId, answer: Answer): boolean
  /**
   * Takes a manual action at any time, apart from any decision (`ClientMessage::Manual`). `reply` hears once what became
   * of it: taken (the batch that starts with it came back) or refused with the server's reason, which then does not
   * land in the notice; without a `reply` a refusal lands in the notice. It also hears of an action the connection
   * lost. False when the socket is not open.
   */
  manual(action: ManualAction, reply?: ManualReply): boolean
  /** Gives up the game. */
  concede(): boolean
  /**
   * Asks the server to set (`on`) or clear the stop at `step` of `side`'s turns, where this seat is given priority
   * even with nothing to do; `keep` false is a one-turn stop, true a lasting one. The store's `stops` follows when the
   * server says so, not before. Nothing is sent, and false returned, for a step that cannot hold a stop (untap and
   * cleanup, which the server refuses) and when the socket is not open.
   */
  setStop(side: StopSide, step: Step, on: boolean, keep: boolean): boolean
  /**
   * Asks the server for a Full Control mode and stores whether it is held for every later game; the store's
   * `fullControl` follows when the server says so. False when the socket is not open.
   */
  setFullControl(mode: FullControlMode): boolean
  /**
   * Asks the server to hold this seat at its own end step until it ends the turn (`on`), or not, and stores the choice
   * for every later game. The store's `endTurnByHand` follows when the server says so. False when the socket is not open.
   */
  setEndTurnByHand(on: boolean): boolean
  /**
   * Asks the server to answer this seat's trigger order and combat damage with the plain answer, as `choices` say; the
   * store's `autoChoices` follows when the server says so. False when the socket is not open.
   */
  setAutoChoices(choices: AutoChoices): boolean
  /**
   * Asks the server to let the ability `object` is on the stack, and every later one like it, resolve unasked for the rest
   * of the game; the store's `autoYields` follows when the server says so. False when the socket is not open.
   */
  autoYield(object: ObjectId): boolean
  /** Takes back the yield to `ability`; the store follows when the server says so. False when the socket is not open. */
  clearAutoYield(ability: AutoYield): boolean
  /**
   * Asks the server to answer this seat's questions about its own triggers by `rule` for the rest of the game, from the
   * next question on; the store's `autoSkips` follows when the server says so. False when the socket is not open.
   */
  autoSkip(rule: AutoSkip): boolean
  /** Takes back the rule with the key of `rule`; the store follows when the server says so. False when the socket is not open. */
  cancelAutoSkip(rule: AutoSkip): boolean
  /**
   * Casts `card` (an instant or a flash card in hand) at this seat's next priority window: asks the server for that
   * window (Full Control `NextWindow`, which asks whatever the seat holds) and casts the card when the decision comes,
   * if it is castable then; otherwise the decision is shown as usual. Null forgets the card and gives the window back
   * when this asked for it. False when the socket is not open.
   */
  castWhenAsked(card: ObjectId | null): boolean
  /**
   * Asks the server to pass priority for this seat until `until`, so it is not asked again until something happens
   * (see `ClientMessage::Yield`). The store's `yielding` follows when the server says so, not before, and the
   * pending priority decision goes with it; false when the socket is not open and while Full Control is on, which
   * the server refuses.
   */
  yieldUntil(until: YieldUntil): boolean
  /** Asks the server to end this seat's yield; `yielding` becomes null when it confirms. False when the socket is not open. */
  cancelYield(): boolean
  /** Asks the table to take back this seat's last cast, activation or land play (`takeBackOffer`). False when the socket is not open. */
  takeBack(): boolean
  /** Answers the open take-back request; the seat leaves `waiting` at once. False when the socket is not open. */
  voteTakeBack(approve: boolean): boolean
  /** Clears the take-back notice. */
  dismissTakeBackNotice(): void
  /** Takes back the pass the table holds for this seat (`passHeld`). False when the socket is not open. */
  takeBackPass(): boolean
  /** Takes back this seat's passes to the step `goBackOffer` names. False when the socket is not open. */
  goBack(): boolean
  /** Clears the go-back refusal. */
  dismissGoBackRefusal(): void
  /** Answers the open go-back request; the seat leaves `waiting` at once. False when the socket is not open. */
  voteGoBack(approve: boolean): boolean
  /** Withdraws this seat's open go-back request. False when the socket is not open. */
  cancelGoBack(): boolean
  /** Clears the notice of how a go-back request ended. */
  dismissGoBackNotice(): void
  /** Says `text` to the table (trimmed, at most `MAX_CHAT_CHARS` characters). `calls` are the people picked from the list of names. */
  chat(text: string, calls?: readonly ChatWho[]): boolean
  /** Sends a GIF as a line of its own. */
  sendGif?(gif: ChatGif): boolean
  /** Puts an emoji on a line of the chat or takes one's own away; absent where nobody can talk, as in a replay. */
  reactToLine?(line: number, emoji: string, on: boolean): boolean
  /** Shows the table an emoji for a moment, about an object on the stack if one is named. */
  reactToTable?(emoji: string, about?: ObjectId): boolean
  /** Calls `listener` for every reaction to the table; the answer stops it. */
  onTableReaction?(listener: (reaction: TableReaction) => void): () => void
  /** Advises teammate `to` on their opening decision (CR 805.3a). False when the socket is not open. */
  consult(to: PlayerId, advice: OpeningAdvice): boolean
  /** For a spectator, moves to the side of `seat`, or to the table's (null). False when the socket is not open. */
  watchFrom(seat: PlayerId | null): boolean
  /**
   * Keeps this seat's hand from spectators in this game, or shows it again; the store's `handHidden` follows when the
   * server says so. False when the socket is not open.
   */
  hideHand(on: boolean): boolean
  /** Asks the server for a fresh snapshot; the escape hatch when the game looks stuck. */
  resync(): boolean
  /** Clears the notice. */
  dismissNotice(): void
  /** Clears the word that a move was taken back. */
  dismissWorking(): void
  /** Forgets the seat's due lines (`dueLines`): the seat says it applied them. Nothing is sent. */
  clearDueLines(): void
}

type Of<T extends ServerMessage['type']> = Extract<ServerMessage, { type: T }>
type StatusEvent = Extract<SocketEvent, { type: 'status' }>

const NOTICES = {
  unreadable: 'Ignored a message from the server that this page could not read.',
  stale: 'Another player was faster, so your last answer did not count.',
  withdrawn: 'Another player acted first, so your play was not made.',
  internal:
    'The server hit an internal error and your last action may not have counted. Use resync if the game looks stuck.',
  illegal: (detail: string) => `That answer is not allowed: ${detail}`,
  refused: (detail: string) => `The server did not accept that: ${detail}`,
  lost: 'the connection was interrupted before the server answered; the log shows whether it counted.',
}

/** Whether an answer only passed priority. */
const isPass = (answer: Answer | null): boolean =>
  answer !== null && typeof answer === 'object' && 'Priority' in answer && answer.Priority === 'Pass'

/** How long after a refused Resync the next one goes out. */
const RESYNC_AGAIN_MS = 1000

/** Creates a session; it does nothing until `connect()`. */
export function createSession(deps: SessionDeps): Session {
  const store = createPlayStore()
  const { getState, setState } = store
  // Bookkeeping of the current connection, not state a screen needs.
  let awaitingSnapshot = false
  // True from a Resync until its Snapshot: a busy table refuses the Resync, and it is then sent again.
  let resyncing = false
  let resyncTimer: number | null = null
  // The default stops this session gave its seat, until the player sets a stop: an account's own then replace them.
  let givenStops: readonly Stop[] | null = null
  // How many settings the page sent by itself at the last `Welcome`: the server refuses each for a seat that is out.
  let unasked = 0
  let lastAnswered: number | null = null
  // The Priority decision this seat asked to yield in. The server passes for it at once, but says so (`Yielding`) only
  // when the yield lasts past the step; the game moving on while it waits is the other sign, since nothing happens then.
  let yieldedFor: DecisionId | null = null
  // The previews asked for and not yet answered, oldest first: the server answers each one, in order.
  let asked: { decision: DecisionId; key: string; order: number }[] = []
  // Everything sent that a reply can belong to is numbered, so a refusal goes to the oldest question it can answer.
  let sentCount = 0
  const manuals = createManualLedger()
  // The newest Answer sent and not yet followed by news from the server.
  let answeredAt: number | null = null
  // Who draws the reactions to the table.
  const tableReactions = new Set<(reaction: TableReaction) => void>()
  // False once an older server has refused a Preview as a message it does not know.
  let previewsKnown = true
  // True from a seat's Welcome until the connection drops: the server then holds settings the preferences can correct.
  let welcomed = false
  // While connected, an account's preferences that arrive after the Welcome (a page loaded straight into a game)
  // still reach the seat before the decisions they cover.
  let stopReplaced: (() => void) | null = null
  // The side the snapshot under way is seen from (`Watching`), shown with it: one without the other would turn the table
  // to a hand that is not there.
  let nextSide: Of<'Watching'> | null = null
  // True from a Welcome to the first snapshot after it.
  let rejoined = false
  const socket = new GameSocket({ ...deps, onEvent, watchSide: () => savedWatchSide(deps.game) })
  const timers = deps.timers ?? browserTimers
  // The clocks of the seats that are away; a snapshot starts them afresh.
  const awayClocks = createAwayClocks(timers, (away) => setState({ away }))
  // The one timer that keeps `clock` in step with the pending decision; cancelled whenever that decision goes.
  let clockTimer: number | null = null
  store.subscribe((state, previous) => {
    if (state.pending !== previous.pending) syncClock(state.pending)
  })

  /** Starts, restarts or stops the clock for `pending`, counting from now: the moment its message arrived. */
  function syncClock(pending: PlayState['pending']): void {
    if (clockTimer !== null) timers.clearTimeout(clockTimer)
    clockTimer = null
    if (pending === null || pending.deadlineMs === undefined) {
      if (getState().clock !== null) setState({ clock: null })
      return
    }
    const { id, deadlineMs: totalMs } = pending
    const endsAt = timers.now() + totalMs
    const tick = (): void => {
      clockTimer = null
      const leftMs = endsAt - timers.now()
      if (leftMs <= 0) {
        // The server has answered for this seat, or is about to; either way this prompt is over.
        if (getState().pending?.id === id) setState({ pending: null, preview: null })
        return
      }
      setState({ clock: { id, totalMs, leftMs } })
      // Wake when the whole seconds left change: for 9.5 s that is in half a second, for 9 s in a full one. A timer
      // that fires a hair early finds itself just above the boundary and asks for the hair that is left.
      clockTimer = timers.setTimeout(tick, leftMs - 1000 * (Math.ceil(leftMs / 1000) - 1))
    }
    tick()
  }

  function onEvent(event: SocketEvent): void {
    switch (event.type) {
      case 'status':
        onStatus(event)
        return
      case 'message':
        onMessage(event.message)
        return
      case 'frame_error':
        setState({ notice: NOTICES.unreadable })
        return
    }
  }

  function onStatus(event: StatusEvent): void {
    const live = event.status === 'connecting' || event.status === 'open'
    if (!live) {
      // A decision, its id and a pending resync belong to one connection; the next Snapshot starts fresh.
      welcomed = false
      awaitingSnapshot = false
      resyncDone()
      lastAnswered = null
      yieldedFor = null
      asked = []
      answeredAt = null
      manuals.settleAll({ ok: false, reason: NOTICES.lost, lost: true })
    }
    setState((state) => ({
      status: event.status,
      attempt: event.attempt,
      notice: event.reason ?? (event.status === 'connecting' ? null : state.notice),
      pending: live ? state.pending : null,
      answered: live ? state.answered : null,
      // Only a live connection hears of the lobby; once it is gone the roster is no longer the server's latest word.
      lobby: live ? state.lobby : null,
      preview: live ? state.preview : null,
    }))
  }

  function onMessage(message: ServerMessage): void {
    switch (message.type) {
      case 'Welcome':
        rejoined = true
        awaitingSnapshot = false
        lastAnswered = null
        yieldedFor = null
        asked = []
        previewsKnown = true
        setState({
          seat: message.player,
          heldSeat: null,
          seatCount: message.seats,
          // A joining seat is told again who watches, and that it hides its hand.
          watchers: [],
          handHidden: false,
          yielding: message.yielding,
          stops: message.stops,
          fullControl: message.full_control,
          endTurnByHand: message.end_turn_by_hand,
          autoChoices: message.auto_choices,
          autoYields: message.auto_yields,
          autoSkips: message.auto_skips,
          castWhenAsked: null,
          // The server tells a joining seat its offer and the open request again.
          takeBackOffer: null,
          takeBackRequest: null,
          passHeld: false,
          goBackOffer: null,
          goBackRefused: null,
          goBackRequest: null,
          working: null,
        })
        // A spectator holds no seat, so it has no settings to bring the server up to date with.
        if (deps.watch !== true) {
          welcomed = true
          if (deps.savedPrefs === false) return
          const prefs = flowPrefs()
          const takes = takesDefaultStops(message)
          if (takes) givenStops = prefs.defaultStops
          const facts = {
            game: message.game,
            stops: message.stops,
            endTurnByHand: message.end_turn_by_hand,
            autoChoices: message.auto_choices,
            autoYields: message.auto_yields,
            fullControl: message.full_control,
          }
          const requests = welcomeRequests(facts, prefs, takes)
          unasked = requests.length
          for (const request of requests) socket.send(request)
        }
        return
      case 'Yielding':
        onYielding(message)
        return
      case 'Stops':
        // The server sends every stop it holds each time, so the newest list simply replaces the last.
        setState({ stops: message.stops })
        return
      case 'FullControl':
        setState({ fullControl: message.mode })
        return
      case 'EndTurnByHand':
        setState({ endTurnByHand: message.on })
        return
      case 'AutoChoices':
        setState({ autoChoices: message.choices })
        return
      case 'AutoYields':
        setState({ autoYields: message.yields })
        if (deps.savedPrefs !== false) saveAutoYields(message.yields)
        return
      case 'AutoSkips':
        setState({ autoSkips: message.rules })
        return
      case 'Lobby':
        // The server sends the whole roster each time, so the newest one simply replaces the last.
        setState({
          lobby: {
            seats: message.seats,
            needed: message.needed,
            ...(message.teams === undefined ? {} : { teams: message.teams }),
          },
        })
        return
      case 'Snapshot':
        onSnapshot(message)
        return
      case 'Events':
        onEvents(message)
        return
      case 'Decision':
        onDecision(message)
        return
      case 'Withdrawn':
        onWithdrawn(message)
        return
      case 'Forecast':
        onForecast(message)
        return
      case 'Chat':
        setState((state) => {
          const line = lineOf(message)
          const called =
            hearsPerson(talkPrefs(), line.by) &&
            callsSelf(line, { seat: mySeat(state), watcher: state.chatSelf })
          return { chat: appendChat(state.chat, line), ...(called ? { chatCalled: line } : {}) }
        })
        return
      case 'ChatRoom':
        setState((state) => ({
          chat: mergeRoom(state.chat, message.lines),
          chatCalled:
            missedCall(
              state.chat,
              message.lines.filter((line) => hearsPerson(talkPrefs(), line.by)),
              { seat: mySeat(state), watcher: message.you ?? null },
            ) ?? state.chatCalled,
          chatReactions: reactionsOf(message.lines),
          chatSelf: message.you ?? null,
          gifKey: message.gif_key ?? null,
        }))
        return
      case 'ChatReacted':
        setState((state) => ({
          chatReactions: withReactions(state.chatReactions, message.line, message.reactions),
        }))
        return
      case 'TableReacted':
        // Not in the store: it is over in a moment, and nothing of the table is drawn again for it.
        for (const listener of tableReactions)
          listener({ emoji: message.emoji, by: message.by, about: message.about })
        return
      case 'ChatRefused':
        setState({ chatRefused: { reason: message.reason, at: timers.now() } })
        return
      case 'Consulted':
        setState((state) => ({
          advice: {
            ...state.advice,
            [message.to]: {
              from: message.from,
              advice: message.advice,
              mulligans: state.view?.players.find((player) => player.seat === message.to)?.mulligans ?? 0,
            },
          },
        }))
        return
      case 'Error':
        onError(message)
        return
      case 'GameOver':
        socket.retire()
        setState({
          result: message.result,
          phase: 'over',
          pending: null,
          answered: null,
          deciding: [],
          preview: null,
          yielding: null,
          castWhenAsked: null,
          takeBackOffer: null,
          takeBackRequest: null,
          passHeld: false,
          goBackOffer: null,
          goBackRequest: null,
          working: null,
        })
        return
      case 'PassHeld':
        setState({ passHeld: message.held })
        return
      case 'GoBackOffer':
        setState({ goBackOffer: message.offer })
        return
      case 'GoBackRefused':
        setState({ goBackRefused: message.reason })
        return
      case 'GoBackAsked':
        setState({
          goBackRequest: {
            offer: message.offer,
            waiting: message.waiting,
            deadlineMs: message.deadline_ms,
            at: Date.now(),
          },
          goBackNotice: null,
        })
        return
      case 'GoBackEnded':
        setState({ goBackRequest: null, goBackNotice: { offer: message.offer, outcome: message.outcome } })
        return
      case 'TakeBackOffer':
        setState({ takeBackOffer: message.offer })
        return
      case 'TakeBackAsked':
        setState({
          takeBackRequest: {
            offer: message.offer,
            waiting: message.waiting,
            deadlineMs: message.deadline_ms,
            at: Date.now(),
          },
          takeBackNotice: null,
        })
        return
      case 'TakeBackEnded':
        setState({
          takeBackRequest: null,
          takeBackNotice: { offer: message.offer, outcome: message.outcome },
        })
        return
      case 'TakeBackRefused':
        setState({ takeBackNotice: { refused: message.reason } })
        return
      case 'EndedByAdmin':
        // The socket stops itself and the page says why; nothing is left to answer.
        setState({ pending: null, deciding: [], preview: null, yielding: null, castWhenAsked: null })
        return
      case 'Bank':
        // A spent extension has no event to carry it; an earned one arrives in the table of the batch.
        setState((state) =>
          state.view === null ? {} : { view: withBank(state.view, message.seat, message.bank) },
        )
        return
      case 'Presence':
        // Who is away is the view's; the time before the game acts for them is the session's clock.
        setState((state) =>
          state.view === null ? {} : { view: withPresence(state.view, message.seat, message.connected) },
        )
        awayClocks.presence(message.seat, message.connected, message.deadline_ms)
        return
      case 'Working':
        setState({ working: message.stage === 'Done' ? null : message.stage })
        return
      case 'Deciding':
        setState({ deciding: message.seats })
        return
      case 'Spectators':
        setState({ watchers: message.watchers })
        return
      case 'Watching':
        nextSide = message
        return
      case 'HandHidden':
        setState({ handHidden: message.on })
        return
      case 'DeckPictures':
        // Each sync repeats the list; an equal one keeps its reference, so the prefetch does not start over.
        setState((state) => {
          const decks = message.decks ?? []
          return {
            ...(JSON.stringify(state.deckPictures) === JSON.stringify(message.cards)
              ? {}
              : { deckPictures: message.cards }),
            ...(JSON.stringify(state.deckLists) === JSON.stringify(decks) ? {} : { deckLists: decks }),
            ...(state.seenCards.length === 0 ? {} : { seenCards: [] }),
          }
        })
        return
      case 'CardsSeen':
        setState((state) => ({ seenCards: mergeSeen(state.seenCards, message.cards) }))
        return
      case 'DecksRevealed':
        // The table's own lines in the chat: who drew which deck, told once as the game starts.
        setState((state) => ({
          chat: message.decks.reduce(
            (chat, deck) => appendChat(chat, { from: deck.seat, text: `drew ${deck.name}`, table: true }),
            state.chat,
          ),
        }))
        return
      default: {
        // Compile-time exhaustiveness: a new `ServerMessage` variant stops building here until it is handled.
        const unhandled: never = message
        void unhandled
      }
    }
  }

  /** Where a spectator sits once `from` holds. */
  function turnedTo(state: PlayState, from: Of<'Watching'>): Partial<PlayState> {
    const side = from.side ?? null
    return {
      seat: side ?? state.seatCount,
      watchSide: side,
      // A player who is out keeps their seat: who they are in the chat and in the result.
      heldSeat: deps.watch === true ? null : mySeat(state),
      tableOnly: from.table_only === true,
      // What one side knew of a card is not told on another: the history comes anew with the snapshot.
      ...(side === state.watchSide ? {} : { log: [], logNames: {}, since: null }),
    }
  }

  /** A player who is out and had chosen a side watches from there again after a reconnect or a reload. */
  function lookAgain(): void {
    if (deps.watch === true || !rejoined) return
    rejoined = false
    const side = savedWatchSide(deps.game)
    if (side !== undefined && teamIsOut(getState())) socket.send({ type: 'WatchFrom', side })
  }

  function onSnapshot(message: Of<'Snapshot'>): void {
    awaitingSnapshot = false
    resyncDone()
    lastAnswered = null
    answeredAt = null
    yieldedFor = null
    // The snapshot follows every refusal of what was sent before the resync it answers, so no action is still in doubt.
    manuals.settleAll({ ok: true })
    awayClocks.clear()
    const from = nextSide
    nextSide = null
    setState((held) => {
      const turned = from === null ? {} : turnedTo(held, from)
      const state = { ...held, ...turned }
      const view = fromSnapshot(state.view, message.state)
      const objectsById = view.objects === state.view?.objects ? state.objectsById : indexById(view.objects)
      return {
        ...turned,
        view,
        viewAt: Date.now(),
        objectsById,
        // The history is the latest events: a pass or a resolution in it decides, else what was held stays.
        byHand: owesByHand(state.byHand, message.log ?? [], state.seat, state.objectsById, objectsById),
        dueLines: dueLinesAtSnapshot(
          state.dueLines,
          { seq: message.seq, history: message.log ?? [], rewound: message.rewound === true },
          state.view === null ? null : state.seq,
          state.seat,
          state.objectsById,
          objectsById,
        ),
        seq: message.seq,
        pending: null, // the server sends the current decision right after the snapshot
        answered: null,
        preview: null,
        log: mergeHistory(state.log, message.seq, message.log, message.hosts, message.rewound === true),
        logNames: mergeLogNames(state.logNames, message.names),
        since: sinceSnapshot(
          state.since,
          {
            view: state.view,
            objects: state.objectsById,
            names: mergeLogNames(state.logNames, message.names),
          },
          { view, objects: objectsById },
          {
            history: message.log ?? [],
            missed: message.seq - (state.seq ?? 0),
            rewound: message.rewound === true,
          },
          state.seat,
        ),
        snapshots: state.snapshots + 1,
        phase: state.result === null ? 'playing' : 'over',
        lobby: null, // the game is on, so the roster of the table before it is over
      }
    })
    lookAgain()
  }

  function onEvents(batch: Of<'Events'>): void {
    if (awaitingSnapshot) return
    const state = getState()
    const view =
      state.view === null
        ? fromFirstBatch(batch)
        : batch.from_seq === state.seq
          ? applyBatch(state.view, batch)
          : null
    if (view === null) {
      // Wait for the Snapshot only if the Resync really went out.
      awaitingSnapshot = resync()
      return
    }
    // The game has moved on past the decision this seat yielded in, so the server has passed for it.
    const passed = yieldedFor !== null && state.pending?.id === yieldedFor
    yieldedFor = null
    const objectsById = view.objects === state.view?.objects ? state.objectsById : indexById(view.objects)
    answeredAt = null
    // The batch that starts with a seat's own manual action is the server's yes to the oldest one it asked for.
    if (state.seat !== null) {
      for (const event of batch.events) if (isManualOf(event, state.seat)) manuals.settle({ ok: true })
    }
    setState({
      view,
      viewAt: Date.now(),
      objectsById,
      seq: batchEnd(batch),
      byHand: owesByHand(state.byHand, batch.events, state.seat, state.objectsById, objectsById),
      dueLines: dueLinesAfter(state.dueLines, batch.events, state.seat, state.objectsById, objectsById),
      log: appendLog(state.log, batch.from_seq, batch.events, state.objectsById, objectsById, batch.shown),
      since: sinceAfter(
        state.since,
        { view: state.view, objects: state.objectsById, names: state.logNames },
        { view, objects: objectsById },
        batch.events,
        state.seat,
      ),
      logNames: rememberDeparted(state.logNames, state.objectsById, batch.gone, batch.shown),
      phase: state.result === null ? 'playing' : 'over',
      lobby: null,
      answered: null,
      ...(passed ? { pending: null, preview: null } : {}),
    })
  }

  function onDecision(message: Of<'Decision'>): void {
    // After a gap the server repeats the pending decision behind the snapshot it sends; before that the ids may be unknown.
    if (awaitingSnapshot || message.id === lastAnswered) return
    answeredAt = null
    setState({
      pending: {
        id: message.id,
        ...asShown(message.decision, message.asking),
        ...(message.deadline_ms === undefined ? {} : { deadlineMs: message.deadline_ms }),
        ...(message.show_after_ms === undefined ? {} : { showAfterMs: message.show_after_ms }),
        ...(message.asking === undefined ? {} : { asking: message.asking }),
      },
      answered: null,
      preview: null,
    })
    const card = getState().castWhenAsked
    const kind = message.decision.kind
    if (card === null || !('Priority' in kind)) return
    // The window the click asked for: the card is cast if it can be, and the decision stays on screen if not.
    setState({ castWhenAsked: null })
    if (kind.Priority.castable.includes(card)) answerPending({ Priority: { CastSpell: card } })
  }

  /** A question asked before this seat held priority is over; a play it was answered with is said, for it was not made. */
  function onWithdrawn(message: Of<'Withdrawn'>): void {
    if (awaitingSnapshot) return
    setState((state) => ({
      ...(state.pending?.id === message.decision ? { pending: null, preview: null } : {}),
      ...(message.decision === lastAnswered ? { answered: null } : {}),
      ...(message.played ? { notice: NOTICES.withdrawn } : {}),
    }))
  }

  function answerPending(answer: Answer, same = false): boolean {
    const { pending } = getState()
    if (
      pending === null ||
      !socket.send({
        type: same ? 'AnswerSame' : 'Answer',
        decision: pending.id,
        answer: asAnswered(pending.counts, answer),
      })
    )
      return false
    lastAnswered = pending.id
    sentCount += 1
    answeredAt = sentCount
    // Whoever answers the next question has seen the notice; it lies over the players at the top until it goes.
    setState({ pending: null, answered: answer, preview: null, notice: null })
    return true
  }

  function onYielding(message: Of<'Yielding'>): void {
    // A yield that starts has passed for the priority decision on screen (or is about to), so that prompt is over.
    // Other decisions stay: the server still asks for attackers, blockers and the like.
    setState((state) => {
      const passed =
        message.until !== null && state.pending !== null && 'Priority' in state.pending.decision.kind
      return passed ? { yielding: message.until, pending: null, preview: null } : { yielding: message.until }
    })
  }

  function onForecast(message: Of<'Forecast'>): void {
    const request = asked.shift()
    // The server answered this preview after any manual action sent before it, and a refusal comes before an answer.
    if (request !== undefined) manuals.settleBefore(request.order)
    // The server answers every preview, in order. Only the answer to the newest one says anything about the choice
    // on screen, and only while its decision is the pending one.
    if (request === undefined || asked.length > 0) return
    const { pending } = getState()
    if (pending === null || pending.id !== message.decision || request.decision !== message.decision) return
    const { changes } = message
    setState({
      preview: {
        decision: message.decision,
        key: request.key,
        forecast: message.forecast,
        ...(changes === undefined || changes.length === 0 ? {} : { changes }),
      },
    })
  }

  /** Whether this page's seat has left a game that goes on; nothing the page sent by itself counts for it then. */
  function isOut(): boolean {
    const { view, seat } = getState()
    return view?.players.some((player) => player.seat === seat && player.lost !== null) === true
  }

  function onError(message: Of<'Error'>): void {
    // A refusal is the server's word on the answer in flight too: a card it refused goes back to the hand.
    const { answered } = getState()
    if (answered !== null) setState({ answered: null })
    switch (message.code) {
      case 'StaleDecision':
        // In a shared turn a teammate acts in the same moment: a pass that came late lost nothing, and the next question stands.
        if (!isPass(answered)) setState({ notice: NOTICES.stale })
        resyncUnlessWaiting()
        return
      case 'IllegalAnswer':
        // A refused manual action changes nothing, so it needs no resync; its sender says why in its own words.
        if (manualRefused(message.message, answeredAt) === 'told') return
        if (message.refusal !== undefined) {
          setState({ notice: refusalNotice(message.refusal, getState().objectsById) })
          resyncUnlessWaiting()
          return
        }
        setState({ notice: NOTICES.illegal(message.message) })
        resyncUnlessWaiting()
        return
      case 'BadMessage': {
        yieldedFor = null
        if (unasked > 0 && isOut()) {
          unasked -= 1
          return
        }
        // The oldest question in flight owns the refusal: a manual action sent before the previews is not a preview.
        const owner = manualRefused(message.message, asked[0]?.order)
        if (owner === 'told') return
        if (owner === 'silent') {
          setState({ notice: NOTICES.refused(message.message) })
          return
        }
        // A server that predates previews refuses each Preview as a message it does not know. That is no news for
        // the player: stop asking and let the prompts say the outcome shows after confirming.
        if (asked.shift() !== undefined) {
          previewsKnown = false
          return
        }
        setState({ notice: NOTICES.refused(message.message) })
        return
      }
      case 'Internal':
        if (manualRefused(NOTICES.internal, answeredAt) === 'told') return
        setState({ notice: NOTICES.internal })
        // The answer in flight was not used, and its question is still open.
        if (answeredAt !== null) resyncUnlessWaiting()
        return
      case 'Unfinished':
        // The move was not used, and the server asks the same decision again: its prompt opens once more.
        lastAnswered = null
        yieldedFor = null
        if (resyncing) resyncTimer ??= timers.setTimeout(resync, RESYNC_AGAIN_MS)
        // The refused seat reads the server's sentence, so the table's own word on it is not needed twice.
        if (manualRefused(message.message, answeredAt) === 'told') setState({ working: null })
        else setState({ working: null, notice: message.message })
        return
      case 'UnknownGame':
      case 'UnsupportedVersion':
        return // the socket stops itself and reports why through its status
    }
  }

  /**
   * Gives a refusal to the oldest manual action in flight unless `rival`, the send order of an older question, owns it
   * instead. `told`: its sender heard the reason; `silent`: it owns the refusal but nobody listens, so the notice shows it.
   */
  function manualRefused(reason: string, rival: number | null | undefined): 'told' | 'silent' | null {
    const first = manuals.oldest()
    if (first === null || (rival !== null && rival !== undefined && rival < first)) return null
    return manuals.settle({ ok: false, reason }) ? 'told' : 'silent'
  }

  /** Brings the seat's settings in line with preferences that replaced the ones its Welcome was answered with. */
  function onReplaced(): void {
    if (!welcomed) return
    const given = givenStops
    if (given !== null && getState().stops.every((stop) => given.some((g) => sameStop(g, stop)))) {
      givenStops = flowPrefs().defaultStops
      for (const request of stopRequests(given, givenStops)) socket.send(request)
    }
    const { endTurnByHand, autoChoices, autoYields, fullControl } = getState()
    for (const request of settingRequests({ endTurnByHand, autoChoices, autoYields, fullControl }))
      socket.send(request)
  }

  function resyncUnlessWaiting(): void {
    if (!awaitingSnapshot) resync()
  }

  /** Asks for the game as the server holds it; false when nothing was sent. */
  function resync(): boolean {
    resyncDone()
    resyncing = socket.send({ type: 'Resync' })
    return resyncing
  }

  function resyncDone(): void {
    resyncing = false
    if (resyncTimer !== null) timers.clearTimeout(resyncTimer)
    resyncTimer = null
  }

  return {
    store,
    connect() {
      if (deps.savedPrefs !== false) stopReplaced ??= onPrefsReplaced(onReplaced)
      socket.connect()
    },
    disconnect() {
      stopReplaced?.()
      stopReplaced = null
      socket.disconnect()
    },
    ready: () => socket.send({ type: 'Ready' }),
    notReady: () => socket.send({ type: 'NotReady' }),
    answer: answerPending,
    preview(decision, answer) {
      const { pending } = getState()
      if (!previewsKnown || pending === null || pending.id !== decision) return false
      if (!socket.send({ type: 'Preview', decision, answer })) return false
      sentCount += 1
      asked.push({ decision, key: previewKey(answer), order: sentCount })
      return true
    },
    manual(action, reply) {
      if (!socket.send({ type: 'Manual', action })) return false
      sentCount += 1
      manuals.add(sentCount, reply)
      return true
    },
    concede: () => socket.send({ type: 'Concede' }),
    setStop(side, step, on, keep) {
      if (!canHoldStop(step) || !socket.send({ type: 'SetStop', side, step, on, keep })) return false
      givenStops = null
      return true
    },
    setFullControl(mode) {
      if (!socket.send({ type: 'FullControl', mode })) return false
      saveFullControlHeld(mode === 'Held')
      return true
    },
    setAutoChoices(choices) {
      if (!socket.send({ type: 'AutoChoices', choices })) return false
      saveAutoChoices(choices)
      return true
    },
    autoYield: (object) => socket.send({ type: 'AutoYield', object }),
    clearAutoYield: (ability) => socket.send({ type: 'ClearAutoYield', ability }),
    autoSkip: (rule) => socket.send({ type: 'AutoSkip', rule }),
    cancelAutoSkip: (rule) => socket.send({ type: 'CancelAutoSkip', rule }),
    setEndTurnByHand(on) {
      if (!socket.send({ type: 'EndTurnByHand', on })) return false
      saveEndTurnByHand(on)
      return true
    },
    castWhenAsked(card) {
      const { castWhenAsked: queued, fullControl } = getState()
      if (card === null) {
        // Give back only the window this asked for; a mode the player chose stays.
        if (
          queued !== null &&
          fullControl === 'NextWindow' &&
          !socket.send({ type: 'FullControl', mode: 'Off' })
        )
          return false
        setState({ castWhenAsked: null })
        return true
      }
      if (fullControl === 'Off' && !socket.send({ type: 'FullControl', mode: 'NextWindow' })) return false
      setState({ castWhenAsked: card })
      return true
    },
    yieldUntil(until) {
      if (getState().fullControl !== 'Off' || !socket.send({ type: 'Yield', until })) return false
      const { pending } = getState()
      yieldedFor = pending !== null && 'Priority' in pending.decision.kind ? pending.id : null
      return true
    },
    cancelYield: () => socket.send({ type: 'CancelYield' }),
    takeBack: () => socket.send({ type: 'TakeBack' }),
    takeBackPass: () => socket.send({ type: 'TakeBackPass' }),
    goBack() {
      if (!socket.send({ type: 'GoBack' })) return false
      setState({ goBackRefused: null })
      return true
    },
    dismissGoBackRefusal: () => setState({ goBackRefused: null }),
    voteGoBack(approve) {
      if (!socket.send({ type: 'GoBackVote', approve })) return false
      // The seat has answered; the server's next word on the request says the same.
      setState(({ goBackRequest: request, seat }) =>
        request === null
          ? {}
          : { goBackRequest: { ...request, waiting: request.waiting.filter((at) => at !== seat) } },
      )
      return true
    },
    cancelGoBack: () => socket.send({ type: 'CancelGoBack' }),
    dismissGoBackNotice: () => setState({ goBackNotice: null }),
    voteTakeBack(approve) {
      if (!socket.send({ type: 'TakeBackVote', approve })) return false
      // The seat has answered; the server's next word on the request says the same.
      setState(({ takeBackRequest: request, seat }) =>
        request === null
          ? {}
          : { takeBackRequest: { ...request, waiting: request.waiting.filter((at) => at !== seat) } },
      )
      return true
    },
    dismissTakeBackNotice: () => setState({ takeBackNotice: null }),
    chat(text, calls = []) {
      const line = text.trim()
      if (line === '') return false
      if ([...line].length > MAX_CHAT_CHARS) {
        setState({ chatRefused: { reason: 'TooLong', at: timers.now() } })
        return false
      }
      const sent = socket.send({
        type: 'Chat',
        text: line,
        ...(calls.length === 0 ? {} : { calls: [...calls] }),
      })
      if (sent) setState({ chatRefused: null })
      return sent
    },
    sendGif: (gif) => socket.send({ type: 'ChatGif', gif }),
    reactToLine: (line, emoji, on) => socket.send({ type: 'ChatReact', line, emoji, on }),
    reactToTable: (emoji, about) =>
      socket.send({ type: 'TableReact', emoji, ...(about === undefined ? {} : { about }) }),
    onTableReaction(listener) {
      tableReactions.add(listener)
      return () => void tableReactions.delete(listener)
    },
    watchFrom: (seat) => {
      const side = seat === null ? ('Table' as const) : { Player: seat }
      saveWatchSide(deps.game, side)
      return socket.send({ type: 'WatchFrom', side })
    },
    hideHand: (on) => socket.send({ type: 'HideHand', on }),
    consult: (to, advice) => socket.send({ type: 'Consult', to, advice }),
    resync,
    dismissNotice: () => setState({ notice: null }),
    dismissWorking: () => setState({ working: null }),
    clearDueLines: () => setState({ dueLines: [] }),
  }
}
