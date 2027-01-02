/**
 * Selectors for the table. A component reads exactly what it draws: a card its own object and combat role, a row the
 * ids of its cards. Those that return a new array are meant for `useShallow`, which keeps the old one while the
 * items are the same, so a batch that changes one card redraws that card and nothing around it.
 */
import { sharesTurn, teamOf, teammates } from '@/lib/teams'
import { mySeat } from '@/play/store'
import type { PlayState } from '@/play/store'
import type { ObjectId, ObjectView, PlayerId, PlayerView, StateView } from '@/protocol/generated'
import { combatRoleOf, rowOf } from './cardModel'
import type { CombatRole, RowKind } from './cardModel'
import { defaultFocus } from './layout'
import type { BossSides } from './layout'
import { priorityHolders, type BannerInput } from './turnText'

/** One shared empty list, so "nothing" is the same value every time. */
export const NO_IDS: readonly ObjectId[] = []

/** A seat's permanents, split into rows, each in battlefield order. */
export type BattlefieldRows = Record<RowKind, ObjectId[]>

type Objects = Readonly<Record<ObjectId, ObjectView>>

// The shared battlefield is split once per view, however many seats ask.
const splits = new WeakMap<StateView, ReadonlyMap<PlayerId, BattlefieldRows>>()

/** The battlefield by controller and row. Cached per view; a view is never changed, only replaced. */
export function splitBattlefield(view: StateView, objects: Objects): ReadonlyMap<PlayerId, BattlefieldRows> {
  const cached = splits.get(view)
  if (cached !== undefined) return cached
  const bySeat = new Map<PlayerId, BattlefieldRows>()
  // A phased-out permanent keeps its place at the end of its row as a ghost: it comes back (CR 702.26).
  for (const id of [...(view.battlefield.cards ?? NO_IDS), ...(view.phased_out ?? NO_IDS)]) {
    const object = objects[id]
    if (object === undefined) continue
    let rows = bySeat.get(object.controller)
    if (rows === undefined) {
      rows = { creatures: [], other: [], lands: [] }
      bySeat.set(object.controller, rows)
    }
    rows[rowOf(object)].push(id)
  }
  splits.set(view, bySeat)
  return bySeat
}

/** The ids in one row of a seat's battlefield; wrap in `useShallow`. */
export function battlefieldRow(state: PlayState, seat: PlayerId, row: RowKind): readonly ObjectId[] {
  if (state.view === null) return NO_IDS
  return splitBattlefield(state.view, state.objectsById).get(seat)?.[row] ?? NO_IDS
}

/** How many permanents of each row a seat has, for a tile. */
export function battlefieldCounts(state: PlayState, seat: PlayerId): Record<RowKind, number> {
  const rows = state.view === null ? undefined : splitBattlefield(state.view, state.objectsById).get(seat)
  return {
    creatures: rows?.creatures.length ?? 0,
    other: rows?.other.length ?? 0,
    lands: rows?.lands.length ?? 0,
  }
}

/** Whether a seat controls nothing on the battlefield. */
export function isBattlefieldEmpty(state: PlayState, seat: PlayerId): boolean {
  const { creatures, other, lands } = battlefieldCounts(state, seat)
  return creatures + other + lands === 0
}

/** A seat's view of its own player, or undefined for a seat that is not at the table. */
export function playerOf(state: PlayState, seat: PlayerId): PlayerView | undefined {
  return state.view?.players.find((player) => player.seat === seat)
}

/** The seat whose hand the viewer plays from: the active player while the viewer controls them (CR 722), else the viewer. */
export function handSeat(state: PlayState, viewer: PlayerId): PlayerId {
  const turn = state.view?.turn
  return turn !== undefined && turn.controlled_by === viewer ? turn.active : viewer
}

/** The role of one object in the current combat; a string, so it needs no `useShallow`. */
export function combatRoleIn(state: PlayState, id: ObjectId): CombatRole | null {
  return state.view === null ? null : combatRoleOf(state.view.combat, id)
}

/** The objects in exile that `seat` owns (exile is one shared zone); wrap in `useShallow`. */
export function exileOf(state: PlayState, seat: PlayerId): ObjectId[] {
  const cards = state.view?.exile.cards ?? NO_IDS
  return cards.filter((id) => state.objectsById[id]?.owner === seat)
}

/**
 * Another seat's hand as the view lists it to the viewer (a teammate's, or any under open hands); `null` for the viewer's
 * own hand, which the hand dock draws, and for a hand that is a count only.
 */
export function shownHandOf(player: PlayerView, you: boolean): readonly ObjectId[] | null {
  return you ? null : (player.hand.cards ?? null)
}

/**
 * The cards of the seat's command zone without its emblems, which the pod shows as effect chips; wrap in
 * `useShallow`.
 */
export function commandCardsOf(state: PlayState, seat: PlayerId): readonly ObjectId[] {
  const cards = playerOf(state, seat)?.command.cards ?? NO_IDS
  return cards.filter((id) => state.objectsById[id]?.kind !== 'Emblem')
}

/** The stack, top first; wrap in `useShallow`. */
export function stackTopFirst(state: PlayState): ObjectId[] {
  return [...(state.view?.stack.cards ?? NO_IDS)].reverse()
}

/** The number of seats at the table. */
export function seatCountOf(state: PlayState): number {
  return state.view?.players.length ?? state.seatCount ?? 0
}

/** The value listed most often, the first of several; null for an empty list. */
function mostOften(values: readonly PlayerId[]): PlayerId | null {
  const counts = new Map<PlayerId, number>()
  for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1)
  const most = Math.max(0, ...counts.values())
  return [...counts].find(([, count]) => count === most)?.[0] ?? null
}

/**
 * The opponent a combat is fought with, whose creatures the viewer has to see: the player whose creatures attack the
 * viewer or their side, else the player the viewer attacks; of several the one with the most of the attackers. Null
 * outside combat. In Two-Headed Giant the attackers may be the teammate's of the active player.
 */
function combatFocusOf(view: StateView, objects: Objects, seat: PlayerId): PlayerId | null {
  const mine = new Set([seat, ...teammates(view.house_rules?.teams, seat)])
  const attacks = view.combat.attackers.flatMap(({ object, target }) => {
    const from = objects[object]?.controller
    const at = 'Player' in target ? target.Player : objects[target.Planeswalker]?.controller
    return from === undefined || at === undefined ? [] : [{ from, at }]
  })
  const theirs = attacks.filter(({ from, at }) => mine.has(at) && !mine.has(from)).map(({ from }) => from)
  return (
    mostOften(theirs) ??
    mostOften(attacks.filter(({ from, at }) => from === seat && !mine.has(at)).map(({ at }) => at))
  )
}

/**
 * The opponent to show large when nobody chose one: the one a combat is fought with, else the one the turn names
 * (`defaultFocus`), which may be the one shown until now (`kept`). A number, so it needs no `useShallow`.
 */
export function defaultFocusOf(state: PlayState, kept: PlayerId | null = null): PlayerId | null {
  const { view, seat } = state
  if (view === null || seat === null) return null
  const fought = combatFocusOf(view, state.objectsById, seat)
  if (fought !== null) return fought
  const eliminated = view.players.filter((player) => player.lost !== null).map((player) => player.seat)
  return defaultFocus(view.players.length, seat, {
    active: view.turn.active,
    acting: state.objectsById[view.stack.cards?.at(-1) ?? -1]?.controller ?? null,
    kept,
    eliminated,
  })
}

/** Whether turns are being played: the stage is Turns and the game has no result; a boolean, so it needs no `useShallow`. */
export function turnsRunning(state: PlayState): boolean {
  const { view } = state
  return view !== null && view.stage === 'Turns' && view.result === null
}

/**
 * Whether `seat` has the turn of a running game: the active player, and in Two-Headed Giant their teammate too. Every
 * seat sees the same, so a cue made from it leaks nothing.
 */
export function isActiveSeat(state: PlayState, seat: PlayerId): boolean {
  const view = state.view
  return (
    view !== null &&
    turnsRunning(state) &&
    !turnLeft(state) &&
    sharesTurn(view.house_rules?.teams, seat, view.turn.active)
  )
}

/** Whether the turn goes on without an active player, whose seat has left the game (CR 800.4); no seat is then the active one. */
export function turnLeft(state: PlayState): boolean {
  return turnsRunning(state) && state.view?.turn.active_left === true
}

/** Whether `seat` holds priority, alone or with their team (CR 805.5); public, like the turn. */
export function holdsPriority(state: PlayState, seat: PlayerId): boolean {
  const priority = state.view?.priority
  return priority !== undefined && priority !== null && priorityHolders(priority).includes(seat)
}

/** Whether it is this seat's own turn in a running game, never a spectator's; a boolean, so it needs no `useShallow`. */
export function isYourTurn(state: PlayState): boolean {
  const { seat } = state
  return seat !== null && state.view?.spectator !== true && isActiveSeat(state, seat)
}

/** Whether this seat may still concede: it is in the game, which has not ended. */
export function canConcede(state: PlayState): boolean {
  const { view, seat } = state
  if (seat === null || view === null || view.spectator === true || state.phase !== 'playing') return false
  if (view.stage === 'Finished' || view.result !== null) return false
  const player = playerOf(state, seat)
  return player !== undefined && player.lost === null
}

/** Whether this page's player and their whole team are out of a game that goes on, so they may look from any side. */
export function teamIsOut(state: PlayState): boolean {
  const { view } = state
  const seat = mySeat(state)
  if (view === null || seat === null || view.result !== null || view.stage === 'Finished') return false
  if (view.spectator === true && state.heldSeat === null) return false
  const team = teammates(view.house_rules?.teams, seat)
  const mates = view.players.filter((player) => player.seat === seat || team.includes(player.seat))
  return mates.length > 0 && mates.every((player) => player.lost !== null)
}

/** Whether stops and Full Control mean anything: the seat is still in a running game. */
export function canSetStops(state: PlayState): boolean {
  return canConcede(state)
}

/** In Two-Headed Giant, the teammate who shares the active player's turn (CR 805.3); undefined in any other game. */
export function turnTeammate({ view }: Pick<PlayState, 'view'>): PlayerId | undefined {
  if (view === null || view.house_rules?.teams?.mode !== 'two_headed_giant') return undefined
  return teammates(view.house_rules.teams, view.turn.active)[0]
}

/** Where the game is, as a replay's strip says it (`replayLine`). */
export function bannerInputOf(state: PlayState): BannerInput {
  const view = state.view
  return {
    stage: view?.stage ?? 'PreGame',
    turn: view?.turn.number ?? 0,
    round: view?.turn.round ?? 0,
    active: view?.turn.active ?? 0,
    step: view?.turn.step ?? 'Untap',
    left: turnLeft(state),
    teammate: turnTeammate(state),
    party: turnParty(state),
  }
}

/**
 * Under shared team turns, the seats of a party whose turn it is, the active player first: a team of more than one
 * player without a boss (the boss's side goes by the boss's name). Empty in any other game or turn.
 */
export function turnParty({ view }: Pick<PlayState, 'view'>): PlayerId[] {
  const teams = view?.house_rules?.teams
  if (view === null || teams?.mode !== 'shared_turns') return []
  const party = view.players
    .map((player) => player.seat)
    .filter((seat) => sharesTurn(teams, seat, view.turn.active))
  const boss = view.players.some((player) => party.includes(player.seat) && player.boss != null)
  return party.length > 1 && !boss ? party : []
}

/**
 * The sides of a fight against a boss: the seat with a boss view and every seat of its team (its minions), the boss
 * first; null at a table without a boss.
 */
export function bossSidesOf(view: StateView | null): BossSides | null {
  const boss = view?.players.find((player) => player.boss !== undefined && player.boss !== null)
  if (view === null || boss === undefined) return null
  const teams = view.house_rules?.teams ?? null
  const team = teamOf(teams, boss.seat)
  const side = view.players
    .map((player) => player.seat)
    .filter((seat) => seat !== boss.seat && team !== null && teamOf(teams, seat) === team)
  return { boss: boss.seat, enemies: [boss.seat, ...side] }
}

/** `bossSidesOf` as a string ("2,3,4", the boss first; "" without a boss), so a selector needs no `useShallow`. */
export function bossSidesKey(state: PlayState): string {
  return bossSidesOf(state.view)?.enemies.join(',') ?? ''
}

/** The sides a `bossSidesKey` names; null for "". */
export function parseBossSides(key: string): BossSides | null {
  const enemies = key === '' ? [] : key.split(',').map(Number)
  const [boss] = enemies
  return boss === undefined ? null : { boss, enemies }
}
