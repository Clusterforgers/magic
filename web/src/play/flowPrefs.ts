/**
 * The viewer's pace preferences, shared by every game: the pinned stops a new game starts with, whether the seat ends
 * its own turns by hand, the decisions the server answers for it, and whether Full Control stays held. A signed-in
 * account keeps them on the server (`attachAccount`); a guest keeps them in `localStorage`. A session applies them at
 * `Welcome` (`welcomeRequests`), and again when an account's copy replaces them mid-game (`onPrefsReplaced`).
 */
import { useSyncExternalStore } from 'react'
import type {
  AutoChoices,
  AutoYield,
  ClientMessage,
  FullControlMode,
  HandSort,
  Stop,
} from '@/protocol/generated'
import { DEFAULT_HAND_SORT, legacyHandSort, readHandSort, sameHandSort } from './handSort'
import { isStackStops, stackStopsOf } from './stackStops'
import { canHoldStop } from './stops'

/** The `localStorage` key of the default stops. */
export const DEFAULT_STOPS_KEY = 'mtg.defaultStops'
/** The `localStorage` key of the end-turn-by-hand choice. */
export const END_TURN_KEY = 'mtg.endTurnByHand'
/** The `localStorage` key of the auto choices. */
export const AUTO_CHOICES_KEY = 'mtg.autoChoices'
/** The `localStorage` key of the abilities always yielded to. */
export const AUTO_YIELDS_KEY = 'mtg.autoYields'
/** The `localStorage` key of Full Control held: `on` while it carries into every game. */
export const FULL_CONTROL_KEY = 'mtg.fullControlHeld'
/** The `localStorage` key of the hand sort. */
export const HAND_SORT_KEY = 'mtg.handSort'
/** The `localStorage` key an older page kept the hand sort under ("types", "mana" or "drawn"). */
export const LEGACY_HAND_SORT_KEY = 'magic.handSort'
/** The `localStorage` key of the games the default stops were given to. */
export const APPLIED_KEY = 'mtg.defaultStopsApplied'
/** How many games `APPLIED_KEY` remembers. */
export const APPLIED_LIMIT = 50

/** The preferences at one moment. */
export interface FlowPrefs {
  /** The pinned stops a new game starts with; `DEFAULT_STOPS` when none were saved. */
  defaultStops: readonly Stop[]
  /** Whether the seat ends its own turns by hand. */
  endTurnByHand: boolean
  /** The decisions the server answers for the seat. */
  autoChoices: AutoChoices
  /** The abilities the seat always yields to, in every game. */
  autoYields: readonly AutoYield[]
  /** How the hand dock orders a hand the viewer did not drag, in every game. */
  handSort: HandSort
  /** Whether Full Control held ("Held until I turn it off") carries into every game until turned off. */
  fullControlHeld: boolean
}

/** Every flag of `AutoChoices`, each kept and applied on its own. */
const AUTO_FLAGS = [
  'order_triggers',
  'assign_damage',
  'smart_stops',
  'skip_triggers',
  'auto_pay',
  'auto_pay_all',
  'show_payment',
  'pay_settled',
  'skip_idle',
] as const

const listeners = new Set<() => void>()
/** Told when an account's copy replaces the preferences, so a game already joined catches up with them. */
const replacedListeners = new Set<() => void>()
let current: FlowPrefs | null = null
/** Where the preferences are saved while an account is signed in; none keeps them in `localStorage`. */
let account: ((prefs: FlowPrefs) => void) | null = null

// Storage can throw on access (blocked site data) or be missing; the preferences then live for the page only.
function readItem(key: string): string | null {
  try {
    return window.localStorage.getItem(key)
  } catch {
    return null
  }
}

function writeItem(key: string, value: string | null): void {
  try {
    if (value === null) window.localStorage.removeItem(key)
    else window.localStorage.setItem(key, value)
  } catch {
    // Kept for this page only.
  }
}

function parseJson(text: string | null): unknown {
  if (text === null) return null
  try {
    return JSON.parse(text) as unknown
  } catch {
    return null
  }
}

/**
 * The stops pinned for a viewer who saved none, as the server holds them for a new account: the own declare
 * attackers step and postcombat main phase, so the turn never runs past the attack or the second main by itself.
 */
export const DEFAULT_STOPS: readonly Stop[] = [
  { side: 'Own', step: 'DeclareAttackers', keep: true },
  { side: 'Own', step: 'Main2', keep: true },
]

/** The stored stops that are still well formed: a side, a step that can hold a stop, and lasting; `DEFAULT_STOPS` when none were saved. */
function readStops(): Stop[] {
  const text = readItem(DEFAULT_STOPS_KEY)
  if (text === null) return [...DEFAULT_STOPS]
  const raw = parseJson(text)
  if (!Array.isArray(raw)) return []
  return raw.flatMap((item: unknown) => {
    if (typeof item !== 'object' || item === null) return []
    const { side, step } = item as Record<string, unknown>
    if (
      (side !== 'Own' && side !== 'Opponent') ||
      typeof step !== 'string' ||
      !canHoldStop(step as Stop['step'])
    )
      return []
    return [{ side, step: step as Stop['step'], keep: true }]
  })
}

/** The auto choices of a viewer who saved none, as the server holds them for a new account. */
const DEFAULT_AUTO: AutoChoices = {
  order_triggers: false,
  assign_damage: false,
  smart_stops: false,
  pay_settled: true,
}

/** The stored auto choices: each flag is on only when stored as true, `pay_settled` unless stored as false. */
function readAuto(): AutoChoices {
  const raw = parseJson(readItem(AUTO_CHOICES_KEY))
  const flags = typeof raw === 'object' && raw !== null ? (raw as Record<string, unknown>) : {}
  return {
    order_triggers: flags.order_triggers === true,
    assign_damage: flags.assign_damage === true,
    smart_stops: flags.smart_stops === true,
    skip_triggers: flags.skip_triggers === true,
    auto_pay: flags.auto_pay === true,
    auto_pay_all: flags.auto_pay_all === true,
    show_payment: flags.show_payment === true,
    pay_settled: flags.pay_settled !== false,
    skip_idle: flags.skip_idle === true,
    // Left out unless a level other than the first was stored.
    ...(isStackStops(flags.stack_stops) && flags.stack_stops !== 'All'
      ? { stack_stops: flags.stack_stops }
      : {}),
  }
}

/** The stored yields that are still well formed: a name and the words, both text. */
function readYields(): AutoYield[] {
  const raw = parseJson(readItem(AUTO_YIELDS_KEY))
  if (!Array.isArray(raw)) return []
  return raw.flatMap((item: unknown) => {
    if (typeof item !== 'object' || item === null) return []
    const { name, text } = item as Record<string, unknown>
    return typeof name === 'string' && typeof text === 'string' ? [{ name, text }] : []
  })
}

/** The stored hand sort, else the one an older page kept, else "as drawn". */
function readSort(): HandSort {
  return (
    readHandSort(parseJson(readItem(HAND_SORT_KEY))) ??
    legacyHandSort(readItem(LEGACY_HAND_SORT_KEY)) ??
    DEFAULT_HAND_SORT
  )
}

/** The preferences now: the stored ones, else `DEFAULT_STOPS`, `DEFAULT_AUTO` and everything else off. */
export function flowPrefs(): FlowPrefs {
  current ??= readLocal()
  return current
}

function change(next: FlowPrefs): void {
  current = next
  for (const listener of listeners) listener()
}

/** The preferences this browser's storage holds. */
function readLocal(): FlowPrefs {
  return {
    defaultStops: readStops(),
    endTurnByHand: readItem(END_TURN_KEY) === 'on',
    autoChoices: readAuto(),
    autoYields: readYields(),
    handSort: readSort(),
    fullControlHeld: readItem(FULL_CONTROL_KEY) === 'on',
  }
}

/** Keeps `next` where the viewer's preferences live now and shows it. */
function store(next: FlowPrefs): void {
  if (account === null) {
    writeItem(DEFAULT_STOPS_KEY, JSON.stringify(next.defaultStops))
    writeItem(END_TURN_KEY, next.endTurnByHand ? 'on' : null)
    const auto = { ...next.autoChoices, pay_settled: next.autoChoices.pay_settled === true }
    writeItem(AUTO_CHOICES_KEY, sameAuto(auto, DEFAULT_AUTO) ? null : JSON.stringify(auto))
    writeItem(AUTO_YIELDS_KEY, next.autoYields.length === 0 ? null : JSON.stringify(next.autoYields))
    writeItem(
      HAND_SORT_KEY,
      sameHandSort(next.handSort, DEFAULT_HAND_SORT) ? null : JSON.stringify(next.handSort),
    )
    writeItem(FULL_CONTROL_KEY, next.fullControlHeld ? 'on' : null)
  } else account(next)
  change(next)
}

/** Whether `a` and `b` leave the same decisions to the server; a flag left out counts as off. */
function sameAuto(a: AutoChoices, b: AutoChoices): boolean {
  return (
    AUTO_FLAGS.every((flag) => (a[flag] === true) === (b[flag] === true)) &&
    stackStopsOf(a) === stackStopsOf(b)
  )
}

/** Whether `prefs` are what a new account has. */
function isDefault(prefs: FlowPrefs): boolean {
  return (
    sameStops(prefs.defaultStops, DEFAULT_STOPS) &&
    !prefs.endTurnByHand &&
    sameAuto(prefs.autoChoices, DEFAULT_AUTO) &&
    prefs.autoYields.length === 0 &&
    sameHandSort(prefs.handSort, DEFAULT_HAND_SORT) &&
    !prefs.fullControlHeld
  )
}

/** Whether `a` and `b` pin the same stops, in any order. */
function sameStops(a: readonly Stop[], b: readonly Stop[]): boolean {
  return a.length === b.length && a.every((stop) => b.some((other) => sameStop(stop, other)))
}

/** Whether `a` and `b` stand at the same step of the same side. */
export function sameStop(a: Stop, b: Stop): boolean {
  return a.side === b.side && a.step === b.step
}

/**
 * Moves the preferences to the signed-in account: `server` replaces them, and `save` gets every later change. An
 * account that holds none yet takes the ones this browser kept.
 */
export function attachAccount(server: FlowPrefs, save: (prefs: FlowPrefs) => void): void {
  const local = readLocal()
  account = save
  if (isDefault(server) && !isDefault(local)) {
    save(local)
    change(local)
  } else change(server)
  for (const listener of replacedListeners) listener()
}

/** Calls `listener` whenever an account's copy replaces the preferences in use; returns the unsubscribe. */
export function onPrefsReplaced(listener: () => void): () => void {
  replacedListeners.add(listener)
  return () => {
    replacedListeners.delete(listener)
  }
}

/** Returns the preferences to this browser's storage, as for a guest. */
export function detachAccount(): void {
  account = null
  change(readLocal())
}

/** Saves the lasting stops of `stops` as the default of every new game; one-turn stops are left out. */
export function saveDefaultStops(stops: readonly Stop[]): void {
  const pinned = stops.filter((stop) => stop.keep).map(({ side, step }) => ({ side, step, keep: true }))
  store({ ...flowPrefs(), defaultStops: pinned })
}

/** Forgets the default stops: a new game starts with none. */
export function resetDefaultStops(): void {
  store({ ...flowPrefs(), defaultStops: [] })
}

/** Stores whether the seat ends its own turns by hand. */
export function saveEndTurnByHand(on: boolean): void {
  store({ ...flowPrefs(), endTurnByHand: on })
}

/** Stores the decisions the server answers for the seat. */
export function saveAutoChoices(choices: AutoChoices): void {
  store({ ...flowPrefs(), autoChoices: choices })
}

/** Stores the abilities the seat always yields to, as the server holds them. */
export function saveAutoYields(yields: readonly AutoYield[]): void {
  const kept = flowPrefs().autoYields
  if (kept.length === yields.length && kept.every((key, i) => sameYield(key, yields[i]))) return
  store({ ...flowPrefs(), autoYields: yields })
}

function sameYield(a: AutoYield, b: AutoYield | undefined): boolean {
  return b !== undefined && a.name === b.name && a.text === b.text
}

/** Stores whether Full Control held carries into every game. */
export function saveFullControlHeld(held: boolean): void {
  if (flowPrefs().fullControlHeld === held) return
  store({ ...flowPrefs(), fullControlHeld: held })
}

/** Stores how the hand dock orders a hand the viewer did not drag. */
export function saveHandSort(sort: HandSort): void {
  if (sameHandSort(flowPrefs().handSort, sort)) return
  store({ ...flowPrefs(), handSort: sort })
}

/** Forgets the cached preferences, so the next read goes to storage again (tests). */
export function resetFlowPrefs(): void {
  current = null
  account = null
  replacedListeners.clear()
}

/** Whether the default stops were not yet given to `game`; the first call for a game also notes that they now are. */
function firstWelcome(game: string): boolean {
  const raw = parseJson(readItem(APPLIED_KEY))
  const games = Array.isArray(raw) ? raw.filter((id): id is string => typeof id === 'string') : []
  if (games.includes(game)) return false
  writeItem(APPLIED_KEY, JSON.stringify([...games, game].slice(-APPLIED_LIMIT)))
  return true
}

/** What a `Welcome` states that the preferences care about. */
export interface WelcomeFacts {
  game: string
  stops: readonly Stop[]
  endTurnByHand: boolean
  autoChoices: AutoChoices
  /** The yields the server holds for the seat; absent counts as none. */
  autoYields?: readonly AutoYield[]
  /** The Full Control mode the server holds for the seat; absent counts as off. */
  fullControl?: FullControlMode
}

/** Whether a seat takes the default stops at this `Welcome`: this browser's first of the game, with no stop held yet. */
export function takesDefaultStops(welcome: Pick<WelcomeFacts, 'game' | 'stops'>): boolean {
  return firstWelcome(welcome.game) && welcome.stops.length === 0
}

/** The requests that turn the lasting stops `from` into `to`. */
export function stopRequests(from: readonly Stop[], to: readonly Stop[]): ClientMessage[] {
  const without = (stops: readonly Stop[], others: readonly Stop[]) =>
    stops.filter((stop) => !others.some((other) => sameStop(stop, other)))
  return [
    ...without(from, to).map(({ side, step }) => ({ side, step, on: false })),
    ...without(to, from).map(({ side, step }) => ({ side, step, on: true })),
  ].map((stop) => ({ type: 'SetStop', ...stop, keep: true }))
}

/** What the server holds for a seat that the settings of the preferences compare against. */
export type HeldSettings = Omit<WelcomeFacts, 'game' | 'stops'>

/**
 * The requests that bring the server in line with the preferences at a `Welcome`: the default stops when the
 * seat takes them (`takesDefaultStops`), then the settings (`settingRequests`).
 */
export function welcomeRequests(
  welcome: WelcomeFacts,
  prefs: FlowPrefs = flowPrefs(),
  takes: boolean = takesDefaultStops(welcome),
): ClientMessage[] {
  return [...(takes ? stopRequests([], prefs.defaultStops) : []), ...settingRequests(welcome, prefs)]
}

/**
 * The requests that bring the seat's settings in line with the preferences: the end-turn-by-hand choice whenever the
 * server holds the other one, the auto choices likewise, the yields the server lacks, and Full Control held when the
 * preferences keep it held and the server does not. A held Full Control is never turned off here: only the player
 * turns it off.
 */
export function settingRequests(held: HeldSettings, prefs: FlowPrefs = flowPrefs()): ClientMessage[] {
  const requests: ClientMessage[] = []
  if (prefs.endTurnByHand !== held.endTurnByHand)
    requests.push({ type: 'EndTurnByHand', on: prefs.endTurnByHand })
  if (!sameAuto(prefs.autoChoices, held.autoChoices))
    requests.push({ type: 'AutoChoices', choices: prefs.autoChoices })
  if (prefs.fullControlHeld && held.fullControl !== 'Held')
    requests.push({ type: 'FullControl', mode: 'Held' })
  return [...requests, ...yieldRequests(held, prefs)]
}

function yieldRequests(welcome: HeldSettings, prefs: FlowPrefs): ClientMessage[] {
  const requests: ClientMessage[] = []
  const held = welcome.autoYields ?? []
  if (prefs.autoYields.some((key) => !held.some((other) => sameYield(key, other))))
    requests.push({ type: 'LoadAutoYields', yields: [...prefs.autoYields] })
  return requests
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** The preferences, redrawn when they change. */
export function useFlowPrefs(): FlowPrefs {
  return useSyncExternalStore(subscribe, flowPrefs, flowPrefs)
}
