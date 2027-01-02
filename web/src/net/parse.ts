/**
 * The wire boundary: turns one WebSocket frame into a typed `ServerMessage` or a `FrameError`, never an exception.
 *
 * The envelope of every message and everything the client logic reads (ids, sequence numbers, the table and its
 * players, objects, event wrappers) is checked. Leaf values such as card faces and option lists are trusted: they
 * come from the generated bindings, which a Rust test keeps in step with the server.
 */
import type {
  AnnouncedStep,
  AsOne,
  AskingView,
  AtStake,
  RunEntryView,
  AbilityRef,
  AttackerForecast,
  AttackerView,
  AutoChoices,
  AutoSkip,
  TriggerKey,
  AutoYield,
  ChoiceTargets,
  CombatForecast,
  CountersOn,
  CreatureForecast,
  DecidingView,
  Decision,
  ErrorCode,
  EventView,
  ForecastDamage,
  FullControlMode,
  LobbySeat,
  LogName,
  ObjectKind,
  ObjectView,
  OpeningAdvice,
  Refusal,
  Unplayable,
  Why,
  PlayerForecast,
  PlayerView,
  ServerMessage,
  StateView,
  Target,
  Step,
  Stop,
  StopSide,
  TableView,
  WatcherView,
  GoBackOffer,
  GoBackRefusal,
  TakeBackKind,
  TakeBackOffer,
  TakeBackOutcome,
  TakeBackRefusal,
  LaterView,
  ListCard,
  PictureCard,
  RevealedDeck,
  SeatList,
  SeenCard,
  TokenPicture,
  WorkStage,
  YieldUntil,
} from '@/protocol/generated'
import { isChatLine, isChatLines, isChatPerson, isChatReactions, isChatRefusal } from './talkFrames'
import { isCount, isFlag, isInt, isListOf, isOneKey, isRecord, isText } from './check'
import { withWholeObjects, wholeObjects } from './alike'
import { isTeams, readHouseRules } from './houseRules'
import { isGameResult, readSeatDeck } from './seatFacts'
import { isOptionalForecast } from './stackForecast'

/** Frames longer than this many characters are dropped unread; the biggest real message is a snapshot of about 50 KB. */
export const MAX_FRAME_CHARS = 1_048_576

/** Why a frame was dropped. */
export type FrameErrorKind = 'not_text' | 'too_large' | 'not_json' | 'unknown_type' | 'bad_shape'

/** A frame that could not be used; `detail` is one line for logs and tests. */
export interface FrameError {
  kind: FrameErrorKind
  detail: string
}

/** The outcome of reading one frame. */
export type ParsedFrame = { ok: true; message: ServerMessage } | { ok: false; error: FrameError }

const MESSAGE_TYPES: Record<ServerMessage['type'], true> = {
  Deciding: true,
  Spectators: true,
  Watching: true,
  HandHidden: true,
  Welcome: true,
  Lobby: true,
  Decision: true,
  Forecast: true,
  Events: true,
  Snapshot: true,
  Chat: true,
  ChatRoom: true,
  ChatRefused: true,
  ChatReacted: true,
  TableReacted: true,
  Consulted: true,
  Error: true,
  GameOver: true,
  Yielding: true,
  Stops: true,
  FullControl: true,
  EndTurnByHand: true,
  AutoChoices: true,
  AutoYields: true,
  AutoSkips: true,
  Bank: true,
  Presence: true,
  Withdrawn: true,
  PassHeld: true,
  TakeBackOffer: true,
  TakeBackAsked: true,
  TakeBackEnded: true,
  TakeBackRefused: true,
  GoBackOffer: true,
  GoBackRefused: true,
  GoBackAsked: true,
  GoBackEnded: true,
  EndedByAdmin: true,
  DecksRevealed: true,
  DeckPictures: true,
  CardsSeen: true,
  Working: true,
}

const ERROR_CODES: Record<ErrorCode, true> = {
  UnsupportedVersion: true,
  BadMessage: true,
  UnknownGame: true,
  StaleDecision: true,
  IllegalAnswer: true,
  Internal: true,
  Unfinished: true,
}

const WORK_STAGES: Record<WorkStage, true> = { Started: true, Done: true, GaveUp: true }

const UNPLAYABLE: Record<Unplayable, true> = {
  Timing: true,
  LandPlayed: true,
  Mana: true,
  Targets: true,
  Cost: true,
  Restricted: true,
}

const PLAIN_WHY = new Set([
  'SorcerySpeed',
  'OwnCondition',
  'SummoningSick',
  'Tapped',
  'LimitSpent',
  'OtherCost',
  'NoWay',
])

const withRefusal = (refusal: Refusal | undefined): { refusal?: Refusal } =>
  refusal === undefined ? {} : { refusal }

/** Whether `value` is a `Why` the words can read: a plain one, or a detailed one with the fields they read. */
function isWhy(value: unknown): value is Why {
  if (isText(value)) return PLAIN_WHY.has(value)
  if (!isRecord(value)) return false
  const [key, ...more] = Object.keys(value)
  const inner = key === undefined ? undefined : value[key]
  if (more.length > 0 || !isRecord(inner)) return false
  switch (key) {
    case 'Target':
      return isText(inner.needs) && isText(inner.zone)
    case 'Mana':
      return Array.isArray(inner.cost) && isCount(inner.at_hand)
    case 'ForbiddenBy':
      return inner.name === undefined || isText(inner.name)
    case 'Part':
    case 'Unmet':
      return isText(inner.needs)
    case 'Counters':
      return isText(inner.counter) && isCount(inner.needs) && isCount(inner.has)
    case 'SplitSecond':
      return isText(inner.name)
    default:
      return false
  }
}

/** The refusal of an `Error`, kept when it names an object and a known reason; a detail it cannot read is left out. */
function refusalOf(value: unknown): Refusal | undefined {
  if (!isRecord(value) || !isCount(value.object) || !isText(value.reason)) return undefined
  if (!Object.hasOwn(UNPLAYABLE, value.reason)) return undefined
  const refusal: Refusal = { object: value.object, reason: value.reason as Unplayable }
  if (isRecord(value.ability) && isCount(value.ability.object) && isCount(value.ability.ability)) {
    refusal.ability = value.ability as AbilityRef
  }
  if (isWhy(value.why)) refusal.why = value.why
  return refusal
}

const YIELD_UNTIL: Record<YieldUntil, true> = {
  Resolve: true,
  EndOfTurn: true,
  MyTurn: true,
  MyTurnThrough: true,
}

const isYieldUntil = (value: unknown): value is YieldUntil =>
  isText(value) && Object.hasOwn(YIELD_UNTIL, value)
// The server states the yield it holds as one of the four words, or null for none; an absent field is not none.
const isYielding = (value: unknown): value is YieldUntil | null => value === null || isYieldUntil(value)

const STOP_SIDES: Record<StopSide, true> = { Own: true, Opponent: true }

// Every step of a turn. The server holds a stop only in a step where a player gets priority (never Untap or Cleanup);
// that rule is the server's to keep, so a step is checked here only to be a step.
const STEPS: Record<Step, true> = {
  Untap: true,
  Upkeep: true,
  Draw: true,
  Main1: true,
  BeginCombat: true,
  DeclareAttackers: true,
  DeclareBlockers: true,
  FirstStrikeDamage: true,
  CombatDamage: true,
  EndCombat: true,
  Main2: true,
  End: true,
  Cleanup: true,
}

const FULL_CONTROL: Record<FullControlMode, true> = { Off: true, NextWindow: true, Held: true }

const isFullControl = (value: unknown): value is FullControlMode =>
  isText(value) && Object.hasOwn(FULL_CONTROL, value)

function isStop(value: unknown): value is Stop {
  return (
    isRecord(value) &&
    isText(value.side) &&
    Object.hasOwn(STOP_SIDES, value.side) &&
    isText(value.step) &&
    Object.hasOwn(STEPS, value.step) &&
    // Whether the stop lasts: the server always says, so a stop without it is not one to show.
    isFlag(value.keep)
  )
}

// The server lists each side and step once (whatever the keep), so a list that repeats one is not one to keep.
function isStopList(value: unknown): value is Stop[] {
  return (
    isListOf(value, isStop) && new Set(value.map((stop) => `${stop.side}/${stop.step}`)).size === value.length
  )
}

const isMessageType = (value: string): value is ServerMessage['type'] => Object.hasOwn(MESSAGE_TYPES, value)
const isErrorCode = (value: unknown): value is ErrorCode => isText(value) && Object.hasOwn(ERROR_CODES, value)
const isWorkStage = (value: unknown): value is WorkStage => isText(value) && Object.hasOwn(WORK_STAGES, value)

const fail = (kind: FrameErrorKind, detail: string): ParsedFrame => ({ ok: false, error: { kind, detail } })

/** Reads one raw frame (`data` of a WebSocket message event) into a server message. */
export function parseFrame(data: unknown): ParsedFrame {
  if (typeof data !== 'string') return fail('not_text', 'binary frames are not part of the protocol')
  if (data.length > MAX_FRAME_CHARS) {
    return fail('too_large', `a frame of ${data.length} characters is over the limit of ${MAX_FRAME_CHARS}`)
  }
  let json: unknown
  try {
    json = JSON.parse(data)
  } catch {
    return fail('not_json', 'the frame is not valid JSON')
  }
  return parseMessage(json)
}

/** Checks an already decoded JSON value and returns it as a server message. */
export function parseMessage(value: unknown): ParsedFrame {
  if (!isRecord(value)) return fail('bad_shape', 'a message must be a JSON object')
  const type = value.type
  if (!isText(type)) return fail('bad_shape', 'a message needs a text "type"')
  if (!isMessageType(type))
    return fail('unknown_type', `unknown message type ${JSON.stringify(type.slice(0, 40))}`)
  const built = build(type, value)
  return typeof built === 'string' ? fail('bad_shape', `${type}: ${built}`) : { ok: true, message: built }
}

const isIdList = (value: unknown): value is number[] => isListOf(value, isCount)

/** A teammate's advice on an opening decision: Keep, Mulligan, or the cards to bottom. */
function isOpeningAdvice(value: unknown): value is OpeningAdvice {
  if (value === 'Keep' || value === 'Mulligan') return true
  return isRecord(value) && Object.keys(value).length === 1 && isIdList(value.Bottom)
}

const isLogName = (value: unknown): value is LogName =>
  isRecord(value) && isCount(value.object) && isText(value.name) && value.name !== ''
// An externally tagged enum value: a bare name for a unit variant, a one-key object for the others.
const isTag = (value: unknown): boolean => isText(value) || isRecord(value)

function isZone(value: unknown): boolean {
  return isRecord(value) && isCount(value.count) && (value.cards === null || isIdList(value.cards))
}

function isPlayerView(value: unknown): value is PlayerView {
  return (
    isRecord(value) &&
    isCount(value.seat) &&
    isInt(value.life) &&
    (value.lost === null || isTag(value.lost)) &&
    isRecord(value.mana) &&
    Array.isArray(value.mana.counts) &&
    value.mana.counts.length === 6 &&
    value.mana.counts.every(isCount) &&
    isCount(value.mulligans) &&
    isTag(value.mulligan) &&
    isZone(value.hand) &&
    isZone(value.library) &&
    isZone(value.graveyard) &&
    isZone(value.command) &&
    isCount(value.bank) &&
    typeof value.connected === 'boolean'
  )
}

function isAttacker(value: unknown): value is AttackerView {
  return (
    isRecord(value) &&
    isCount(value.object) &&
    isTag(value.target) &&
    isFlag(value.blocked) &&
    isIdList(value.blockers)
  )
}

// A one-key object such as `{ Player: 1 }`: the key is one of `tags` and the value an id or seat.
function isTaggedId(value: unknown, tags: readonly string[]): boolean {
  if (!isRecord(value) || !isOneKey(value)) return false
  const [tag] = Object.keys(value)
  return tag !== undefined && tags.includes(tag) && isCount(value[tag])
}

function isForecastDamage(value: unknown): value is ForecastDamage {
  return (
    isRecord(value) &&
    isCount(value.source) &&
    isTaggedId(value.target, ['Player', 'Object']) &&
    isCount(value.amount)
  )
}

function isAttackerForecast(value: unknown): value is AttackerForecast {
  return (
    isRecord(value) &&
    isCount(value.attacker) &&
    isTaggedId(value.target, ['Player', 'Planeswalker']) &&
    isFlag(value.blocked) &&
    isIdList(value.blockers) &&
    isListOf(value.deals, isForecastDamage) &&
    isListOf(value.receives, isForecastDamage)
  )
}

function isCreatureForecast(value: unknown): value is CreatureForecast {
  return (
    isRecord(value) &&
    isCount(value.object) &&
    isCount(value.damage) &&
    isFlag(value.dies) &&
    (value.dealt === undefined || isCount(value.dealt))
  )
}

function isPlayerForecast(value: unknown): value is PlayerForecast {
  return (
    isRecord(value) &&
    isCount(value.player) &&
    isCount(value.damage) &&
    isInt(value.life) &&
    isInt(value.life_after) &&
    isFlag(value.lethal)
  )
}

/** True for the combat forecast of a table view: attackers, creatures and players, each checked down to its leaves. */
export function isCombatForecast(value: unknown): value is CombatForecast {
  return (
    isRecord(value) &&
    isListOf(value.attackers, isAttackerForecast) &&
    isListOf(value.creatures, isCreatureForecast) &&
    isListOf(value.players, isPlayerForecast) &&
    (value.attacked === undefined || isListOf(value.attacked, isCreatureForecast))
  )
}

function isTableView(value: unknown): value is TableView {
  return (
    isRecord(value) &&
    isCount(value.viewer) &&
    isText(value.format) &&
    isText(value.stage) &&
    isCount(value.first_player) &&
    isRecord(value.turn) &&
    isCount(value.turn.number) &&
    isCount(value.turn.round) &&
    isCount(value.turn.active) &&
    (value.turn.active_left === undefined || isFlag(value.turn.active_left)) &&
    isText(value.turn.step) &&
    isCount(value.turn.lands_played) &&
    (value.priority === null ||
      (isRecord(value.priority) &&
        isCount(value.priority.holder) &&
        isIdList(value.priority.passed) &&
        (value.priority.team === undefined || isIdList(value.priority.team)))) &&
    isListOf(value.players, isPlayerView) &&
    isZone(value.battlefield) &&
    isZone(value.stack) &&
    isZone(value.exile) &&
    isRecord(value.combat) &&
    isListOf(value.combat.attackers, isAttacker) &&
    isFlag(value.combat.attackers_declared) &&
    isIdList(value.combat.blockers_declared) &&
    (value.combat_forecast === null || isCombatForecast(value.combat_forecast)) &&
    (value.result === null || isGameResult(value.result)) &&
    (value.house_rules === undefined || readHouseRules(value.house_rules) !== null)
  )
}

const OBJECT_KINDS: Record<ObjectKind, true> = {
  Card: true,
  Token: true,
  Ability: true,
  Emblem: true,
  Dungeon: true,
  Initiative: true,
  Monarch: true,
  Speed: true,
  Radiation: true,
}

// A card, token, ability or emblem; the server leaves the field out for a card, and the other fields out when empty.
function isObjectKindInfo(value: Record<string, unknown>): boolean {
  return (
    (value.kind === undefined || (isText(value.kind) && Object.hasOwn(OBJECT_KINDS, value.kind))) &&
    (value.source === undefined || isCount(value.source)) &&
    (value.targets === undefined || isListOf(value.targets, Array.isArray)) &&
    (value.targets_legal === undefined || isListOf(value.targets_legal, Array.isArray))
  )
}

// The names of an object's keywords; the server leaves the field out while there are none.
const hasKeywordNames = (value: Record<string, unknown>): boolean =>
  value.keywords === undefined || isListOf(value.keywords, isText)

// A counter is its kind (a word, or `{ Other: name }`) and a number.
const isCounter = (value: unknown): value is [unknown, number] =>
  Array.isArray(value) && value.length === 2 && (isText(value[0]) || isRecord(value[0])) && isCount(value[1])

// The counters on a permanent and what it is attached to or has attached; the server leaves each out while it says nothing.
const hasPermanentLinks = (value: Record<string, unknown>): boolean =>
  (value.counters === undefined || isListOf(value.counters, isCounter)) &&
  (value.attached_to === undefined || isCount(value.attached_to)) &&
  (value.attachments === undefined || isIdList(value.attachments))

function isObjectView(value: unknown): value is ObjectView {
  return (
    isRecord(value) &&
    isCount(value.id) &&
    isCount(value.owner) &&
    isCount(value.controller) &&
    isTag(value.zone) &&
    isText(value.name) &&
    (value.mana_cost === null || Array.isArray(value.mana_cost)) &&
    (value.cost_now === undefined || Array.isArray(value.cost_now)) &&
    isListOf(value.supertypes, isText) &&
    isListOf(value.types, isText) &&
    isListOf(value.subtypes, isText) &&
    isListOf(value.colors, isText) &&
    (value.power === null || isInt(value.power)) &&
    (value.toughness === null || isInt(value.toughness)) &&
    Array.isArray(value.abilities) &&
    hasKeywordNames(value) &&
    hasPermanentLinks(value) &&
    isOptionalForecast(value.forecast) &&
    isObjectKindInfo(value) &&
    (value.permanent === null ||
      (isRecord(value.permanent) &&
        isFlag(value.permanent.tapped) &&
        isCount(value.permanent.damage) &&
        isFlag(value.permanent.summoning_sick)))
  )
}

/** True for a whole `StateView` (the table plus its objects) as a snapshot or a fixture carries it. */
export function isStateView(value: unknown): value is StateView {
  return isRecord(value) && isListOf(value.objects, isObjectView) && isTableView(value)
}

/** A seat of the lobby as the wire may send it; the deck is read on its own. */
type SentLobbySeat = Omit<LobbySeat, 'deck'> & { deck?: unknown }

function isLobbySeat(value: unknown): value is SentLobbySeat {
  return (
    isRecord(value) &&
    isCount(value.seat) &&
    isText(value.name) &&
    isFlag(value.connected) &&
    isFlag(value.ready) &&
    // The deck is left out while the seat has none; one that is there must be the facts the table may know.
    (value.deck === undefined || readSeatDeck(value.deck) !== null)
  )
}

/** A checked seat with its deck read whole. */
function lobbySeat(sent: SentLobbySeat): LobbySeat {
  const { deck, ...seat } = sent
  const read = deck === undefined ? null : readSeatDeck(deck)
  return read === null ? seat : { ...seat, deck: read }
}

function isEventView(value: unknown): value is EventView {
  return isRecord(value) && isOneKey(value) && (isTag(value.Public) || isTag(value.Hidden))
}

function isDecision(value: unknown): value is Decision {
  return (
    isRecord(value) &&
    isCount(value.player) &&
    isRecord(value.kind) &&
    isOneKey(value.kind) &&
    Object.values(value.kind).every(isRecord)
  )
}

/** A deck drawn at random as the start reveals it. */
function isRevealedDeck(value: unknown): value is RevealedDeck {
  return isRecord(value) && isCount(value.seat) && isText(value.name)
}

/** A card whose pictures may be loaded ahead: its identity (oracle id, printing id when chosen) and a face count. */
function isPictureCard(value: unknown): value is PictureCard {
  if (!isRecord(value) || !isRecord(value.identity) || !isCount(value.faces) || value.faces < 1) return false
  const { oracle_id: oracle, printing_id: printing } = value.identity
  return isText(oracle) && (printing === undefined || isText(printing))
}

const isIdentity = (value: unknown): boolean =>
  isRecord(value) && isText(value.oracle_id) && (value.printing_id === undefined || isText(value.printing_id))

/** One line of a seat's list: a name, its identity when it has a picture, the copies and a group name. */
function isListCard(value: unknown): value is ListCard {
  return (
    isRecord(value) &&
    isText(value.name) &&
    (value.identity === undefined || isIdentity(value.identity)) &&
    isCount(value.count) &&
    isText(value.group)
  )
}

/** A line of a seat's list and how many of its copies everybody has seen. */
const isSeenCard = (value: unknown): value is SeenCard =>
  isRecord(value) &&
  isCount(value.seat) &&
  isText(value.name) &&
  (value.identity === undefined || isIdentity(value.identity)) &&
  isCount(value.count)

/** A token a deck can make: its name, its types and, optionally, colours, subtypes and power/toughness. */
function isTokenPicture(value: unknown): value is TokenPicture {
  const optionalTexts = (list: unknown) => list === undefined || isListOf(list, isText)
  const optionalInt = (n: unknown) => n === undefined || n === null || isInt(n)
  return (
    isRecord(value) &&
    isText(value.name) &&
    isListOf(value.types, isText) &&
    optionalTexts(value.colors) &&
    optionalTexts(value.supertypes) &&
    optionalTexts(value.subtypes) &&
    optionalInt(value.power) &&
    optionalInt(value.toughness)
  )
}

/** A seat's deck as this viewer may look through it, with the tokens it can make. */
function isSeatList(value: unknown): value is SeatList {
  return (
    isRecord(value) &&
    isCount(value.seat) &&
    isFlag(value.whole) &&
    isListOf(value.cards, isListCard) &&
    isListOf(value.tokens, isTokenPicture)
  )
}

/** A seat and the name of its decision; a name this page does not know yet reads as a plain decision. */
const isRunEntry = (value: unknown): value is RunEntryView =>
  isRecord(value) &&
  [value.object, value.source].every((id) => id === undefined || isCount(id)) &&
  [value.name, value.text].every((words) => words === undefined || isText(words))

const isChoiceTargets = (value: unknown): value is ChoiceTargets =>
  isRecord(value) &&
  value.choice !== undefined &&
  isRecord(value.options) &&
  Array.isArray(value.options.legal)

/** The question an answer leads to: a number, targets, the target of each choice, the cards of a cost or how many cards go to the first place. */
function isThen(value: unknown): boolean {
  if (!isRecord(value)) return false
  if (value.Split !== undefined) return isCount(value.Split)
  if (value.Number !== undefined) return isRecord(value.Number) && isCount(value.Number.min)
  if (value.Choices !== undefined) return isListOf(value.Choices, isChoiceTargets)
  const Cards = value.Cards
  const Targets = value.Targets ?? value.Target
  if (Cards !== undefined)
    return isRecord(Cards) && isCount(Cards.min) && isCount(Cards.max) && Array.isArray(Cards.from)
  return isRecord(Targets) && isCount(Targets.min) && isCount(Targets.max) && Array.isArray(Targets.legal)
}

/** A run of questions answered at once: how many, the card of each, and how many can be a yes. */
const isAsOne = (value: unknown): value is AsOne =>
  isRecord(value) &&
  isCount(value.times) &&
  (value.cards === undefined || isIdList(value.cards)) &&
  (value.most_yes === undefined || isCount(value.most_yes)) &&
  (value.then === undefined || isThen(value.then))

/** Whether `value` is the targets asked for with those of the question (`AskingView.later`). */
function isLater(value: unknown): value is LaterView {
  if (!isRecord(value) || !isRecord(value.options)) return false
  const { min, max, legal } = value.options
  return (
    isCount(min) &&
    isCount(max) &&
    Array.isArray(legal) &&
    (value.apart === undefined || isIdList(value.apart)) &&
    (value.question === undefined || isText(value.question))
  )
}

/** Whether `value` is a target and its share. */
function isShare(value: unknown): value is [Target, number] {
  return Array.isArray(value) && value.length === 2 && isRecord(value[0]) && isCount(value[1])
}

/** Whether `value` is counters of one kind on one permanent. */
function isCountersOn(value: unknown): value is CountersOn {
  return isRecord(value) && isCount(value.on) && isCount(value.count) && value.counter !== undefined
}

/** Whether `value` is a `StepChoice`, a list or a number or words by its one name; a name this page does not know passes. */
function isStepChoice(value: unknown): boolean {
  if (!isRecord(value)) return false
  const names = Object.keys(value)
  const name = names[0]
  if (names.length !== 1 || name === undefined) return false
  const chosen = value[name]
  switch (name) {
    case 'Costs':
    case 'Modes':
      return isListOf(chosen, isText)
    case 'X':
    case 'Number':
      return isCount(chosen)
    case 'Times':
      return isRecord(chosen) && isText(chosen.cost) && isCount(chosen.times)
    case 'Targets':
      return isListOf(chosen, isRecord)
    case 'Shares':
      return isListOf(chosen, isShare)
    case 'Cards':
      return isRecord(chosen) && isIdList(chosen.cards) && isText(chosen.text)
    case 'Counters':
      return isRecord(chosen) && isListOf(chosen.counters, isCountersOn) && isText(chosen.text)
    case 'Option':
      return isRecord(chosen)
    default:
      return true
  }
}

/** Whether `value` is an `AnnouncedStep`: what was chosen, and the `n` of `Answer::Back` that asks it again. */
function isAnnouncedStep(value: unknown): value is AnnouncedStep {
  return isRecord(value) && (value.back === undefined || isCount(value.back)) && isStepChoice(value.chose)
}

/** What asks a decision: ids are whole numbers, words are text, the clause is a pair, a run has entries. */
function isAsking(value: unknown): value is AskingView {
  if (!isRecord(value)) return false
  const { clause, cause, run, steps, as_one, later, places, same, at_stake } = value
  return (
    [value.stack, value.source, value.ability].every((id) => id === undefined || isCount(id)) &&
    [value.name, value.text].every((words) => words === undefined || isText(words)) &&
    (clause === undefined || (isIdList(clause) && clause.length === 2)) &&
    (cause === undefined || (isRecord(cause) && isCount(cause.object) && isText(cause.name))) &&
    (run === undefined ||
      (isRecord(run) && isCount(run.id) && isCount(run.index) && isListOf(run.entries, isRunEntry))) &&
    (steps === undefined || isListOf(steps, isAnnouncedStep)) &&
    (places === undefined || isListOf(places, isText)) &&
    (as_one === undefined || isAsOne(as_one)) &&
    (later === undefined || isListOf(later, isLater)) &&
    (same === undefined || isCount(same)) &&
    (at_stake === undefined || isListOf(at_stake, isAtStake))
  )
}

/** One card or ability a payment may leave no mana for. */
function isAtStake(value: unknown): value is AtStake {
  return (
    isRecord(value) && isCount(value.object) && Array.isArray(value.costs) && value.costs.every(Array.isArray)
  )
}

function isWatcher(value: unknown): value is WatcherView {
  return (
    isRecord(value) &&
    isText(value.name) &&
    (value.side === undefined || isCount(value.side)) &&
    (value.table_only === undefined || typeof value.table_only === 'boolean') &&
    (value.number === undefined || isCount(value.number)) &&
    (value.sees_hands === undefined || typeof value.sees_hands === 'boolean')
  )
}

function isDeciding(value: unknown): value is DecidingView {
  return isRecord(value) && isCount(value.seat) && isText(value.kind)
}

// A string is the name of the offending field, so the caller can say what was wrong.
type Built = ServerMessage | string

/** The settings of a server that predates them: every decision is asked and no smart stop is made. */
const NO_AUTO_CHOICES: AutoChoices = { order_triggers: false, assign_damage: false, smart_stops: false }

/** An `AutoChoices` as an older server sends it, without `smart_stops`. */
type SentAutoChoices = Omit<AutoChoices, 'smart_stops'> & { smart_stops?: boolean }

/** Whether `value` is an `AutoChoices`: two flags, and `smart_stops`, which an older server leaves out. */
function isAutoChoices(value: unknown): value is SentAutoChoices {
  return (
    isRecord(value) &&
    isFlag(value.order_triggers) &&
    isFlag(value.assign_damage) &&
    (value.smart_stops === undefined || isFlag(value.smart_stops)) &&
    (value.skip_triggers === undefined || isFlag(value.skip_triggers)) &&
    (value.auto_pay === undefined || isFlag(value.auto_pay)) &&
    (value.auto_pay_all === undefined || isFlag(value.auto_pay_all)) &&
    (value.show_payment === undefined || isFlag(value.show_payment)) &&
    (value.pay_settled === undefined || isFlag(value.pay_settled)) &&
    (value.skip_idle === undefined || isFlag(value.skip_idle)) &&
    (value.stack_stops === undefined ||
      ['All', 'Answerable', 'Opponents', 'Aimed'].includes(value.stack_stops as string))
  )
}

/** The choices with `smart_stops` read as off where an older server leaves it out. */
function autoChoices(value: SentAutoChoices): AutoChoices {
  return { ...value, smart_stops: value.smart_stops ?? false }
}

/** Whether `value` is an `AutoYield`: the source's name and the ability's words. */
function isAutoYield(value: unknown): value is AutoYield {
  return isRecord(value) && isText(value.name) && isText(value.text)
}

/** Whether `value` is an `AutoSkip`: an answer for an ability, or an order of triggers by name and ability index. */
function isAutoSkip(value: unknown): value is AutoSkip {
  if (!isRecord(value)) return false
  if (value.kind === 'Answer') return isAutoYield(value.ability) && isFlag(value.yes)
  if (value.kind !== 'Order') return false
  return isListOf(value.triggers, isTriggerKey)
}

/** Whether `value` is a `TriggerKey`: a source's name and an ability index. */
function isTriggerKey(value: unknown): value is TriggerKey {
  return isRecord(value) && isText(value.name) && isCount(value.ability)
}

const TAKE_BACK_KINDS: Record<TakeBackKind, true> = { Cast: true, Activation: true, Land: true }

const TAKE_BACK_REFUSALS: Record<TakeBackRefusal, true> = {
  Off: true,
  Nothing: true,
  MovedOn: true,
  OtherPlayerActed: true,
  CardDrawn: true,
  CardRevealed: true,
  LibrarySearched: true,
  LibraryShuffled: true,
  Random: true,
}

function isTakeBackOffer(value: unknown): value is TakeBackOffer {
  return (
    isRecord(value) &&
    isCount(value.player) &&
    isText(value.kind) &&
    Object.hasOwn(TAKE_BACK_KINDS, value.kind) &&
    isText(value.name) &&
    isCount(value.at)
  )
}

function isTakeBackOutcome(value: unknown): value is TakeBackOutcome {
  if (!isRecord(value)) return false
  if (value.type === 'Approved' || value.type === 'Withdrawn') return true
  return (value.type === 'Declined' || value.type === 'TimedOut') && isCount(value.by)
}

const isTakeBackRefusal = (value: unknown): value is TakeBackRefusal =>
  isText(value) && Object.hasOwn(TAKE_BACK_REFUSALS, value)

const GO_BACK_REFUSALS: Record<GoBackRefusal, true> = {
  Off: true,
  Nothing: true,
  Busy: true,
  Acted: true,
  Declared: true,
  Chose: true,
  Changed: true,
  CardDrawn: true,
  CardRevealed: true,
  LibrarySearched: true,
  LibraryShuffled: true,
  Random: true,
  OtherPlayerActed: true,
  MovedOn: true,
}

function isGoBackOffer(value: unknown): value is GoBackOffer {
  return (
    isRecord(value) &&
    isCount(value.player) &&
    isText(value.step) &&
    Object.hasOwn(STEPS, value.step) &&
    isCount(value.active) &&
    isCount(value.at)
  )
}

const isGoBackRefusal = (value: unknown): value is GoBackRefusal =>
  isText(value) && Object.hasOwn(GO_BACK_REFUSALS, value)

function build(type: ServerMessage['type'], v: Record<string, unknown>): Built {
  switch (type) {
    case 'Welcome':
      if (!isCount(v.protocol_version)) return '"protocol_version" must be a whole number'
      if (!isText(v.game)) return '"game" must be text'
      if (!isCount(v.player)) return '"player" must be a seat number'
      if (!isCount(v.seats)) return '"seats" must be a whole number'
      if (!isFlag(v.auto_pass)) return '"auto_pass" must be true or false'
      if (!isYielding(v.yielding))
        return '"yielding" must be Resolve, EndOfTurn, MyTurn, MyTurnThrough or null'
      if (!isStopList(v.stops))
        return '"stops" must be a list of stops (side, step, keep), each side and step once'
      if (!isFullControl(v.full_control)) return '"full_control" must be Off, NextWindow or Held'
      // An older server leaves it out, which reads as off.
      if (v.end_turn_by_hand !== undefined && !isFlag(v.end_turn_by_hand))
        return '"end_turn_by_hand" must be true or false'
      if (v.auto_choices !== undefined && !isAutoChoices(v.auto_choices))
        return '"auto_choices" must hold order_triggers and assign_damage, each true or false'
      if (v.auto_yields !== undefined && !isListOf(v.auto_yields, isAutoYield))
        return '"auto_yields" must be a list of abilities (name, text)'
      if (v.auto_skips !== undefined && !isListOf(v.auto_skips, isAutoSkip))
        return '"auto_skips" must be a list of trigger rules (Answer or Order)'
      return {
        type,
        protocol_version: v.protocol_version,
        game: v.game,
        player: v.player,
        seats: v.seats,
        auto_pass: v.auto_pass,
        yielding: v.yielding,
        stops: v.stops,
        full_control: v.full_control,
        end_turn_by_hand: v.end_turn_by_hand ?? false,
        auto_choices: v.auto_choices === undefined ? NO_AUTO_CHOICES : autoChoices(v.auto_choices),
        auto_yields: v.auto_yields ?? [],
        auto_skips: v.auto_skips ?? [],
      }
    case 'Lobby':
      if (!isListOf(v.seats, isLobbySeat)) {
        return '"seats" must be a list of seats with a name, connected and ready'
      }
      // The lobby is drawn by seat number, so a roster that skips or repeats one is not one to draw.
      if (v.seats.some((seat, index) => seat.seat !== index)) return '"seats" must be listed in seat order'
      if (!isCount(v.needed)) return '"needed" must be a whole number'
      // Absent means every player plays alone; the server never sends null.
      if (v.teams !== undefined && !(isTeams(v.teams) && v.teams.seats.length === v.seats.length)) {
        return '"teams" must name a mode and the team of every seat'
      }
      return {
        type,
        seats: v.seats.map(lobbySeat),
        needed: v.needed,
        ...(v.teams === undefined ? {} : { teams: v.teams }),
      }
    case 'Decision':
      if (!isCount(v.id)) return '"id" must be a whole number'
      if (!isDecision(v.decision)) return '"decision" must name a player and exactly one decision kind'
      // Absent means no clock; the server never sends null, so null is as wrong as text.
      if (v.deadline_ms !== undefined && !isCount(v.deadline_ms)) {
        return '"deadline_ms" must be a whole number of milliseconds'
      }
      if (v.show_after_ms !== undefined && !isCount(v.show_after_ms)) {
        return '"show_after_ms" must be a whole number of milliseconds'
      }
      if (v.asking !== undefined && !isAsking(v.asking)) return '"asking" must say what asks the decision'
      return {
        type,
        id: v.id,
        decision: v.decision,
        ...(v.asking === undefined ? {} : { asking: v.asking }),
        ...(v.deadline_ms === undefined ? {} : { deadline_ms: v.deadline_ms }),
        ...(v.show_after_ms === undefined ? {} : { show_after_ms: v.show_after_ms }),
      }
    case 'Forecast':
      if (!isCount(v.decision)) return '"decision" must be a whole number'
      if (v.forecast !== null && !isCombatForecast(v.forecast)) {
        return '"forecast" must be null or a combat forecast'
      }
      if (!isOptionalForecast(v.changes)) return '"changes" must be a list of forecast lines'
      return {
        type,
        decision: v.decision,
        forecast: v.forecast,
        ...(v.changes === undefined ? {} : { changes: v.changes }),
      }
    case 'Events': {
      if (!isCount(v.from_seq)) return '"from_seq" must be a whole number'
      if (!isListOf(v.events, isEventView)) return '"events" must be a list of Public or Hidden events'
      if (!isTableView(v.table)) return '"table" is not a table view'
      const objects = wholeObjects(v.objects)
      if (!isListOf(objects, isObjectView)) return '"objects" must be a list of objects with ids'
      if (!isIdList(v.gone)) return '"gone" must be a list of ids'
      if (v.shown !== undefined && !isListOf(v.shown, isObjectView)) {
        return '"shown" must be a list of objects with ids'
      }
      if (v.folded !== undefined && !isCount(v.folded)) return '"folded" must be a whole number'
      return {
        type,
        from_seq: v.from_seq,
        events: v.events,
        table: v.table,
        objects,
        gone: v.gone,
        ...(v.shown === undefined ? {} : { shown: v.shown }),
        ...(v.folded === undefined ? {} : { folded: v.folded }),
      }
    }
    case 'Snapshot': {
      if (!isCount(v.seq)) return '"seq" must be a whole number'
      const state = withWholeObjects(v.state)
      if (!isStateView(state)) return '"state" is not a state view'
      // The history of the log and its names are optional, and a server without them leaves the keys out.
      if (v.log !== undefined && !isListOf(v.log, isEventView)) {
        return '"log" must be a list of Public or Hidden events'
      }
      if (v.names !== undefined && !isListOf(v.names, isLogName)) {
        return '"names" must be a list of objects with names'
      }
      if (v.rewound !== undefined && !isFlag(v.rewound)) return '"rewound" must be true or false when present'
      return {
        type,
        seq: v.seq,
        state,
        ...(v.log === undefined ? {} : { log: v.log }),
        ...(v.names === undefined ? {} : { names: v.names }),
        ...(v.rewound === true ? { rewound: true } : {}),
      }
    }
    case 'Chat':
      if (!isCount(v.line)) return '"line" must be a whole number'
      if (!isCount(v.from)) return '"from" must be a seat number'
      if (!isText(v.text)) return '"text" must be a string'
      if (!isChatLine(v)) return '"by" must be a person'
      return { ...v, type }
    case 'ChatRoom':
      if (!isChatLines(v.lines)) return '"lines" must be a list of chat lines'
      if (v.you !== undefined && !isCount(v.you)) return '"you" must be a whole number'
      if (v.gif_key !== undefined && !isText(v.gif_key)) return '"gif_key" must be a string'
      return {
        type,
        lines: v.lines,
        ...(v.you === undefined ? {} : { you: v.you }),
        ...(v.gif_key === undefined ? {} : { gif_key: v.gif_key }),
      }
    case 'ChatReacted':
      if (!isCount(v.line)) return '"line" must be a whole number'
      if (!isChatReactions(v.reactions)) return '"reactions" must be a list of reactions'
      return { type, line: v.line, reactions: v.reactions }
    case 'TableReacted':
      if (!isText(v.emoji)) return '"emoji" must be a string'
      if (!isChatPerson(v.by)) return '"by" must be a person'
      if (v.about !== undefined && !isCount(v.about)) return '"about" must be an object id'
      return { type, emoji: v.emoji, by: v.by, ...(v.about === undefined ? {} : { about: v.about }) }
    case 'ChatRefused':
      if (!isChatRefusal(v.reason)) return '"reason" must be a reason'
      return { type, reason: v.reason }
    case 'Consulted':
      if (!isCount(v.from)) return '"from" must be a seat number'
      if (!isCount(v.to)) return '"to" must be a seat number'
      if (!isOpeningAdvice(v.advice)) return '"advice" must be Keep, Mulligan or Bottom with a list of cards'
      return { type, from: v.from, to: v.to, advice: v.advice }
    case 'Error':
      if (!isErrorCode(v.code)) return '"code" is not a known error code'
      if (!isText(v.message)) return '"message" must be text'
      return { type, code: v.code, message: v.message, ...withRefusal(refusalOf(v.refusal)) }
    case 'GameOver':
      if (!isGameResult(v.result)) return '"result" must be Draw, a Winner or a Team'
      return { type, result: v.result }
    case 'Yielding':
      if (!isYielding(v.until)) return '"until" must be Resolve, EndOfTurn, MyTurn, MyTurnThrough or null'
      return { type, until: v.until }
    case 'Stops':
      if (!isStopList(v.stops))
        return '"stops" must be a list of stops (side, step, keep), each side and step once'
      return { type, stops: v.stops }
    case 'FullControl':
      if (!isFullControl(v.mode)) return '"mode" must be Off, NextWindow or Held'
      return { type, mode: v.mode }
    case 'EndTurnByHand':
      if (!isFlag(v.on)) return '"on" must be true or false'
      return { type, on: v.on }
    case 'AutoChoices':
      if (!isAutoChoices(v.choices))
        return '"choices" must hold order_triggers and assign_damage, each true or false'
      return { type, choices: autoChoices(v.choices) }
    case 'AutoYields':
      if (!isListOf(v.yields, isAutoYield)) return '"yields" must be a list of abilities (name, text)'
      return { type, yields: v.yields }
    case 'AutoSkips':
      if (!isListOf(v.rules, isAutoSkip)) return '"rules" must be a list of trigger rules (Answer or Order)'
      return { type, rules: v.rules }
    case 'Bank':
      if (!isCount(v.seat)) return '"seat" must be a whole number'
      if (!isCount(v.bank)) return '"bank" must be a whole number'
      return { type, seat: v.seat, bank: v.bank }
    case 'Presence':
      if (!isCount(v.seat)) return '"seat" must be a whole number'
      if (typeof v.connected !== 'boolean') return '"connected" must be true or false'
      if (v.deadline_ms !== undefined && !isCount(v.deadline_ms))
        return '"deadline_ms" must be a whole number when present'
      return {
        type,
        seat: v.seat,
        connected: v.connected,
        ...(v.deadline_ms === undefined ? {} : { deadline_ms: v.deadline_ms }),
      }
    case 'Deciding':
      if (!isListOf(v.seats, isDeciding)) return '"seats" must be a list of seats (seat, kind)'
      return { type, seats: v.seats }
    case 'Working':
      if (!isWorkStage(v.stage)) return '"stage" must be Started, Done or GaveUp'
      return { type, stage: v.stage }
    case 'Spectators':
      if (!isCount(v.count)) return '"count" must be a whole number'
      if (!isListOf(v.watchers, isWatcher))
        return '"watchers" must be a list of spectators (name, side, table_only, number, sees_hands)'
      return { type, count: v.count, watchers: v.watchers }
    case 'Watching':
      if (v.side !== undefined && !isCount(v.side)) return '"side" must be a seat when present'
      if (v.table_only !== undefined && typeof v.table_only !== 'boolean')
        return '"table_only" must be true or false when present'
      return {
        type,
        ...(v.side === undefined ? {} : { side: v.side }),
        ...(v.table_only === undefined ? {} : { table_only: v.table_only }),
      }
    case 'HandHidden':
      if (typeof v.on !== 'boolean') return '"on" must be true or false'
      return { type, on: v.on }
    case 'Withdrawn':
      if (!isCount(v.decision)) return '"decision" must be a whole number'
      if (typeof v.played !== 'boolean') return '"played" must be true or false'
      return { type, decision: v.decision, played: v.played }
    case 'PassHeld':
      if (typeof v.held !== 'boolean') return '"held" must be true or false'
      return { type, held: v.held }
    case 'TakeBackOffer':
      if (v.offer !== null && !isTakeBackOffer(v.offer))
        return '"offer" must be null or a take-back offer (player, kind, name, at)'
      return { type, offer: v.offer }
    case 'TakeBackAsked':
      if (!isTakeBackOffer(v.offer)) return '"offer" must be a take-back offer (player, kind, name, at)'
      if (!isIdList(v.waiting)) return '"waiting" must be a list of seats'
      if (!isCount(v.deadline_ms)) return '"deadline_ms" must be a whole number'
      return { type, offer: v.offer, waiting: v.waiting, deadline_ms: v.deadline_ms }
    case 'TakeBackEnded':
      if (!isTakeBackOffer(v.offer)) return '"offer" must be a take-back offer (player, kind, name, at)'
      if (!isTakeBackOutcome(v.outcome))
        return '"outcome" must be Approved, Declined or TimedOut with a seat, or Withdrawn'
      return { type, offer: v.offer, outcome: v.outcome }
    case 'TakeBackRefused':
      if (!isTakeBackRefusal(v.reason)) return '"reason" is not a known take-back refusal'
      return { type, reason: v.reason }
    case 'GoBackOffer':
      if (v.offer !== null && !isGoBackOffer(v.offer))
        return '"offer" must be null or a go-back offer (player, step, active, at)'
      return { type, offer: v.offer }
    case 'GoBackRefused':
      if (!isGoBackRefusal(v.reason)) return '"reason" is not a known go-back refusal'
      return { type, reason: v.reason }
    case 'GoBackAsked':
      if (!isGoBackOffer(v.offer)) return '"offer" must be a go-back offer (player, step, active, at)'
      if (!isIdList(v.waiting)) return '"waiting" must be a list of seats'
      if (!isCount(v.deadline_ms)) return '"deadline_ms" must be a whole number'
      return { type, offer: v.offer, waiting: v.waiting, deadline_ms: v.deadline_ms }
    case 'GoBackEnded':
      if (!isGoBackOffer(v.offer)) return '"offer" must be a go-back offer (player, step, active, at)'
      if (!isTakeBackOutcome(v.outcome))
        return '"outcome" must be Approved, Declined or TimedOut with a seat, or Withdrawn'
      return { type, offer: v.offer, outcome: v.outcome }
    case 'EndedByAdmin':
      if (v.reason !== undefined && !isText(v.reason)) return '"reason" must be text when present'
      return v.reason === undefined ? { type } : { type, reason: v.reason }
    case 'DecksRevealed':
      if (!isListOf(v.decks, isRevealedDeck)) return '"decks" must be a list of decks (seat, name)'
      return { type, decks: v.decks }
    case 'DeckPictures':
      if (!isListOf(v.cards, isPictureCard)) return '"cards" must be a list of cards (identity, faces)'
      if (v.decks !== undefined && !isListOf(v.decks, isSeatList))
        return '"decks" must be a list of seat lists (seat, whole, cards, tokens)'
      return v.decks === undefined ? { type, cards: v.cards } : { type, cards: v.cards, decks: v.decks }
    case 'CardsSeen':
      if (!isListOf(v.cards, isSeenCard)) return '"cards" must be a list of seen cards (seat, name, count)'
      return { type, cards: v.cards }
    default: {
      // Compile-time exhaustiveness: a new `ServerMessage` variant stops building here until it is handled.
      const unhandled: never = type
      return `no reader for message type ${String(unhandled)}`
    }
  }
}
