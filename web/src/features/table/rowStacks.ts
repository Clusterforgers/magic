/**
 * The stacks of a seat's battlefield: which permanents share a box (`group.ts`) read from the store as plain ids, so a
 * tap or a point of damage redraws no row, and how many boxes each row needs once stacks are open (`layoutSeat`).
 */
import type { PlayState } from '@/play/store'
import type { ObjectId, PlayerId, StateView } from '@/protocol/generated'
import { combatRoleOf } from './cardModel'
import type { RowKind } from './cardModel'
import type { FitBox } from './fit'
import { GROUP_OTHERS_BELOW, groupPermanents } from './group'
import type { Groupable, Stack } from './group'
import { fitHeld } from './holdFit'
import type { FitHold } from './holdFit'
import { LANE_LIMITS, fitLanes, wholeLineFloor } from './laneFit'
import type { LaneCounts, LaneFit } from './laneFit'
import { NO_PILES } from './prompt/attackPiles'
import type { Piles } from './prompt/attackPiles'
import { splitBattlefield } from './selectors'
import type { BattlefieldRows } from './selectors'

/** A stack as the battlefield keeps it: the ids of its members in battlefield order, under the key `group.ts` gave it. */
export interface StackIds {
  key: string
  ids: readonly ObjectId[]
  /** The attachments tucked behind a lone host (`tuckedOf`); left out while it has none. */
  tucked?: readonly ObjectId[]
}

/** The stacks of one seat by row. */
export type RowStacks = Record<RowKind, readonly StackIds[]>

/**
 * A seat's stacks twice: `plain` merges lands and tokens, which merge at once, and `merged` every identical card
 * too, for a zone whose cards would fall under `GROUP_OTHERS_BELOW`.
 */
export interface SeatStacks {
  plain: RowStacks
  merged: RowStacks
}

const NO_STACKS: RowStacks = { creatures: [], other: [], lands: [] }

/** A seat with nothing on the battlefield. */
export const NO_SEAT_STACKS: SeatStacks = { plain: NO_STACKS, merged: NO_STACKS }

type Objects = PlayState['objectsById']

/** The order attachments tuck in: Auras, then Equipment, then Fortifications, then anything else attached. */
const TUCK_ORDER = ['Aura', 'Equipment', 'Fortification']

/** Where a kind of attachment tucks in the order: Aura 0, Equipment 1, Fortification 2, anything else 3. */
export const tuckRank = (subtypes: readonly string[] | undefined): number => {
  const rank = TUCK_ORDER.findIndex((kind) => subtypes?.includes(kind) === true)
  return rank === -1 ? TUCK_ORDER.length : rank
}

/**
 * Whether a permanent is drawn tucked behind its host instead of in a box of its own: it is attached to a permanent
 * the viewer sees on the battlefield.
 */
export function isTucked(objects: Objects, id: ObjectId): boolean {
  const host = objects[id]?.attached_to
  return host !== undefined && objects[host]?.zone === 'Battlefield'
}

/** The attachments drawn behind a host, deepest first: Auras, then Equipment, then Fortifications, each in id order. */
export function tuckedOf(objects: Objects, host: ObjectId): ObjectId[] {
  const attached = (objects[host]?.attachments ?? []).filter(
    (id) => objects[id]?.zone === 'Battlefield' && objects[id]?.attached_to === host,
  )
  return attached
    .map((id) => ({ id, rank: tuckRank(objects[id]?.subtypes) }))
    .sort((a, b) => a.rank - b.rank || a.id - b.id)
    .map((entry) => entry.id)
}

/** A stack's ids, with the attachments tucked behind it when it is a lone host. */
function withTucked(key: string, ids: readonly ObjectId[], objects: Objects): StackIds {
  const host = ids.length === 1 ? ids[0] : undefined
  const tucked = host === undefined ? [] : tuckedOf(objects, host)
  return tucked.length === 0 ? { key, ids } : { key, ids, tucked }
}

function stacksOfRows(rows: BattlefieldRows, objects: Objects, view: StateView): SeatStacks {
  const idsOf = (stacks: readonly Stack[]): StackIds[] =>
    stacks.map((stack) =>
      withTucked(
        stack.key,
        stack.members.map((member) => member.id),
        objects,
      ),
    )
  const waiting = new Set((view.lasting ?? []).flatMap((entry) => entry.about ?? []))
  const attacked = new Map(
    view.combat.attackers.map((attacker) => [attacker.object, JSON.stringify(attacker.target)]),
  )
  const permanents = (row: RowKind): Groupable[] => {
    const list: Groupable[] = []
    for (const id of rows[row]) {
      const object = objects[id]
      if (object === undefined || isTucked(objects, id)) continue
      const role = combatRoleOf(view.combat, id)
      const attacks = role === 'attacking' ? attacked.get(id) : undefined
      const waits = waiting.has(id)
      list.push(
        role === null && !waits
          ? object
          : { ...object, role, waits, ...(attacks === undefined ? {} : { attacks }) },
      )
    }
    return list
  }
  const creatures = permanents('creatures')
  const other = permanents('other')
  // Lands merge whatever is asked, so both ways of grouping them are one list.
  const lands = idsOf(groupPermanents(permanents('lands')))
  return {
    plain: { creatures: idsOf(groupPermanents(creatures)), other: idsOf(groupPermanents(other)), lands },
    merged: {
      creatures: idsOf(groupPermanents(creatures, { groupOthers: true })),
      other: idsOf(groupPermanents(other, { groupOthers: true })),
      lands,
    },
  }
}

// The stacks of a view are worked out once however many rows ask, as the split of the battlefield is.
const cache = new WeakMap<StateView, Map<PlayerId, SeatStacks>>()

const alone = (ids: readonly ObjectId[], objects: Objects): StackIds[] =>
  ids.filter((id) => !isTucked(objects, id)).map((id) => withTucked(`#${id}`, [id], objects))

/**
 * The stacks of one seat's battlefield, in the order of each row; with `grouped` false every permanent is a stack of
 * its own. Plain data, so wrap in `useStable`: a tap that moves no permanent from one stack to another changes no ids.
 */
export function battlefieldStacks(state: PlayState, seat: PlayerId, grouped = true): SeatStacks {
  const view = state.view
  if (view === null) return NO_SEAT_STACKS
  if (!grouped) {
    const rows = splitBattlefield(view, state.objectsById).get(seat)
    if (rows === undefined) return NO_SEAT_STACKS
    const objects = state.objectsById
    const single = {
      creatures: alone(rows.creatures, objects),
      other: alone(rows.other, objects),
      lands: alone(rows.lands, objects),
    }
    return { plain: single, merged: single }
  }
  let seats = cache.get(view)
  if (seats === undefined) {
    seats = new Map()
    cache.set(view, seats)
  }
  let stacks = seats.get(seat)
  if (stacks === undefined) {
    const rows = splitBattlefield(view, state.objectsById).get(seat)
    stacks = rows === undefined ? NO_SEAT_STACKS : stacksOfRows(rows, state.objectsById, view)
    seats.set(seat, stacks)
  }
  return stacks
}

/** The stacks with the lands lane left out, both ways of merging: what a board draws while its lands are folded. */
export function foldLands(stacks: SeatStacks): SeatStacks {
  return { plain: { ...stacks.plain, lands: [] }, merged: { ...stacks.merged, lands: [] } }
}

/** Every permanent of the rows, row after row, each host followed by the attachments tucked behind it. */
export function idsOfRows(rows: RowStacks): ObjectId[] {
  return [...rows.creatures, ...rows.other, ...rows.lands].flatMap((stack) => [
    ...stack.ids,
    ...(stack.tucked ?? []),
  ])
}

/** The key of the stack that holds `id`, if any. */
export function keyOf(rows: RowStacks, id: ObjectId): string | undefined {
  for (const row of [rows.creatures, rows.other, rows.lands]) {
    const stack = row.find((candidate) => candidate.ids.includes(id))
    if (stack !== undefined) return stack.key
  }
  return undefined
}

/** A stack as a row draws it. */
export interface RowEntry {
  /** The members, the first being the one drawn while the stack is closed. */
  ids: readonly ObjectId[]
  /** The members are drawn one by one: the player opened the stack, or a prompt needs each of them. A lone permanent is never open. */
  open: boolean
  /** A prompt needs each member, so the player cannot close the stack. */
  held: boolean
  /** The attachments tucked behind a lone host, deepest first; left out while it has none. */
  tucked?: readonly ObjectId[]
}

function entriesOf(
  stack: StackIds,
  opened: ReadonlySet<string>,
  marked: ReadonlySet<ObjectId>,
  piles: Piles,
): RowEntry[] {
  if (stack.ids.length < 2) {
    return stack.tucked === undefined
      ? [{ ids: stack.ids, open: false, held: false }]
      : [{ ids: stack.ids, open: false, held: false, tucked: stack.tucked }]
  }
  // A prompt that takes equal cards as piles splits the stack into them; one the player opened stays open.
  if (stack.ids.every((id) => piles.has(id)) && !opened.has(stack.key)) {
    const parts = new Map<string, ObjectId[]>()
    for (const id of stack.ids) {
      const pile = piles.get(id) ?? ''
      const part = parts.get(pile)
      if (part === undefined) parts.set(pile, [id])
      else part.push(id)
    }
    return [...parts.values()].map((ids) => ({ ids, open: false, held: false }))
  }
  const held = stack.ids.some((id) => marked.has(id))
  return [{ ids: stack.ids, open: held || opened.has(stack.key), held }]
}

/** The boxes a row of entries takes: one for a closed stack or a lone permanent, one per member for an open stack. */
export function boxesOf(entries: readonly RowEntry[]): number {
  return entries.reduce((sum, entry) => sum + (entry.open ? entry.ids.length : 1), 0)
}

/** The places a row keeps free for the piles a prompt splits off its stacks. */
const SPLIT_PLACES = 2

/**
 * The boxes a row is fitted for while a prompt takes equal cards as `piles`: places for the first piles that split off
 * are kept free, so choosing one does not wrap the row anew.
 */
export function boxesWithPiles(
  entries: readonly RowEntry[],
  stacks: readonly StackIds[],
  piles: Piles,
): number {
  const boxes = boxesOf(entries)
  if (piles.size === 0) return boxes
  const drawn = new Set(entries.flatMap((entry) => (entry.open ? [] : [entry.ids[0]])))
  const split = stacks.filter((stack) => stack.ids.length > 1 && stack.ids.every((id) => piles.has(id)))
  const parts = split.reduce((sum, stack) => sum + stack.ids.filter((id) => drawn.has(id)).length, 0)
  const members = split.reduce((sum, stack) => sum + stack.ids.length, 0)
  if (parts === 0) return boxes
  return boxes - parts + Math.max(parts, Math.min(members, split.length + SPLIT_PLACES))
}

/**
 * The ids a row draws, in order: the first member of a closed stack, every member of an open one, and after a host
 * the attachments tucked behind it, so the arrow keys reach them.
 */
export function visibleIds(entries: readonly RowEntry[]): ObjectId[] {
  return entries.flatMap((entry) => [
    ...(entry.open || entry.ids.length < 2 ? entry.ids : entry.ids.slice(0, 1)),
    ...(entry.tucked ?? []),
  ])
}

/** The most attachments tucked behind one host of a row; 0 when none is. */
export function depthOf(entries: readonly RowEntry[]): number {
  return entries.reduce((most, entry) => Math.max(most, entry.tucked?.length ?? 0), 0)
}

const sameIds = (a: readonly ObjectId[] | undefined, b: readonly ObjectId[] | undefined): boolean =>
  a === b ||
  (a !== undefined && b !== undefined && a.length === b.length && a.every((id, at) => id === b[at]))

/** Whether two rows draw the same stacks in the same state; keys are no part of it, ids and openness are. */
export function sameEntries(a: readonly RowEntry[], b: readonly RowEntry[]): boolean {
  return (
    a === b ||
    (a.length === b.length &&
      a.every((entry, index) => {
        const other = b[index]
        return (
          other !== undefined &&
          entry.open === other.open &&
          entry.held === other.held &&
          sameIds(entry.ids, other.ids) &&
          sameIds(entry.tucked, other.tucked)
        )
      }))
  )
}

/** What `layoutSeat` needs. */
export interface SeatLayoutInput {
  /** The room inside the zone, or null where nothing is laid out (a test, a hidden zone). */
  box: FitBox | null
  stacks: SeatStacks
  /** `near` is the viewer's own board, `far` an opponent's: their bands mirror each other top to bottom. */
  facing: 'near' | 'far'
  /** The keys of the stacks the player opened. */
  opened: ReadonlySet<string>
  /** The permanents a prompt marks as legal or selected: a stack holding one is held open. */
  marked: ReadonlySet<ObjectId>
  /** The marked permanents that stay in a pile with their equals (`Piles`); none when left out. */
  piles?: Piles
  /** The ghosts in each lane (`useGhosts`); a lane left empty holds its place while they play. */
  held?: Held
  /** The widest card the fit may take, in px (one size for a grid of boards); the ladder's top when left out. */
  most?: number | null
  /** The narrowest card before the zone scrolls, in px (`PHONE_FLOOR_PX` on a phone); the ladder's floor when left out. */
  least?: number | null
  /** The card width and shape the board drew last, which the fit holds while they fit (`fitHeld`); left out, every fit starts afresh. */
  hold?: FitHold | null
}

/** The rows of a seat to draw| null
}

/** The rows of a seat to draw and the fit of its zone. */
export interface SeatLayout {
  rows: Record<RowKind, readonly RowEntry[]>
  /** The stacks the rows come from; their keys name the entries. */
  stacks: RowStacks
  /** True when identical cards that are no lands or tokens were merged too. */
  merged: boolean
  /** The bands and lanes of the zone and their card size; null where there is no box. */
  fit: LaneFit | null
}

function entriesOfRows(
  rows: RowStacks,
  opened: ReadonlySet<string>,
  marked: ReadonlySet<ObjectId>,
  piles: Piles,
): Record<RowKind, RowEntry[]> {
  const entries = (row: readonly StackIds[]): RowEntry[] =>
    row.flatMap((stack) => entriesOf(stack, opened, marked, piles))
  return { creatures: entries(rows.creatures), other: entries(rows.other), lands: entries(rows.lands) }
}

/** The ghosts standing in each lane: an empty lane keeps its place in the fit while its ghosts play. */
export type Held = Partial<Record<RowKind, number>>

/** The boxes of each lane (one for each stack and one for each member of an open one) and its deepest tuck. */
export function laneCounts(rows: Record<RowKind, readonly RowEntry[]>, held: Held = {}): LaneCounts {
  const counts: LaneCounts = {
    creatures: boxesOf(rows.creatures) || (held.creatures ?? 0),
    other: boxesOf(rows.other) || (held.other ?? 0),
    lands: boxesOf(rows.lands) || (held.lands ?? 0),
  }
  const tucked = {
    creatures: depthOf(rows.creatures),
    other: depthOf(rows.other),
    lands: depthOf(rows.lands),
  }
  return tucked.creatures + tucked.other + tucked.lands === 0 ? counts : { ...counts, tucked }
}

/**
 * Draws a seat's battlefield: fits the zone's lanes with lands and tokens merged, and when the cards would fall under
 * `GROUP_OTHERS_BELOW` merges identical cards too and fits again. Every permanent takes one box, tapped or not, and
 * the boxes of the fit are exactly the ones the lanes draw.
 */
export function layoutSeat({
  box,
  stacks,
  facing,
  opened,
  marked,
  piles = NO_PILES,
  held,
  most,
  least,
  hold,
}: SeatLayoutInput): SeatLayout {
  const plain = entriesOfRows(stacks.plain, opened, marked, piles)
  if (box === null) return { rows: plain, stacks: stacks.plain, merged: false, fit: null }
  const floor =
    least == null || !Number.isFinite(least) ? LANE_LIMITS.minWidth : Math.max(LANE_LIMITS.minWidth, least)
  const limits = {
    ...LANE_LIMITS,
    minWidth: floor,
    maxWidth:
      most == null || !Number.isFinite(most)
        ? LANE_LIMITS.maxWidth
        : Math.max(floor, Math.min(LANE_LIMITS.maxWidth, most)),
  }
  const fit = (counts: LaneCounts): LaneFit => {
    const first =
      hold === undefined ? fitLanes(box, counts, facing, limits) : fitHeld(box, counts, facing, limits, hold)
    if (!first.scrolls || floor <= LANE_LIMITS.minWidth) return first
    // Clear of the dock's corner comes before a raised floor: the cards go under it rather than under the dock.
    if (box.notch !== undefined) {
      const lower = fitLanes(box, counts, facing, { ...limits, minWidth: LANE_LIMITS.minWidth })
      return lower.scrolls ? first : lower
    }
    // A zone that scrolls shows whole lines: a floor a little too high for them gives way.
    const whole = wholeLineFloor(box.height, floor)
    return whole === floor ? first : fitLanes(box, counts, facing, { ...limits, minWidth: whole })
  }
  const countsOf = (rows: SeatLayout['rows'], of: RowStacks): LaneCounts => ({
    ...laneCounts(rows, held),
    creatures: boxesWithPiles(rows.creatures, of.creatures, piles) || (held?.creatures ?? 0),
  })
  const plainFit = fit(countsOf(plain, stacks.plain))
  // A zone that scrolls at a raised floor merges identical cards too: fewer boxes to scroll past.
  if (plainFit.cardWidth >= GROUP_OTHERS_BELOW && !plainFit.scrolls) {
    return { rows: plain, stacks: stacks.plain, merged: false, fit: plainFit }
  }
  const merged = entriesOfRows(stacks.merged, opened, marked, piles)
  return {
    rows: merged,
    stacks: stacks.merged,
    merged: true,
    fit: fit(countsOf(merged, stacks.merged)),
  }
}
