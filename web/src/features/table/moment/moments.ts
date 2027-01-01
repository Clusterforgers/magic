/**
 * The moments of a batch that every seat is meant to see: cards a player revealed, dice a player rolled and coins a player
 * flipped. Pure: what stands, for how long and how large. `store.ts` holds them, `TableMoments.tsx` draws them.
 */
import type { LogEntry } from '@/play/store'
import type {
  CoinSide,
  DecisionKind,
  Event,
  ObjectId,
  ObjectView,
  PlayerId,
  Zone,
} from '@/protocol/generated'
import { eventContexts } from '../eventContext'

/** Cards a player revealed to every seat. */
export interface RevealMoment {
  kind: 'reveal'
  key: string
  player: PlayerId
  /** The cards as they looked when shown, in the order revealed. */
  cards: readonly ObjectView[]
  /** The log entry of the first reveal in it: what became of a card is read from there on (`wentWords`). */
  from: number
  /** The spell or ability that made the reveal, by name; null when none was resolving. */
  why: string | null
}

/** A die a player rolled, here or by hand. */
export interface RollMoment {
  kind: 'roll'
  key: string
  player: PlayerId
  sides: number
  result: number
  why: string | null
}

/** A coin a player flipped, for an effect or by hand: the side it came up and, for an effect, the call and whether it won. */
export interface CoinMoment {
  kind: 'coin'
  key: string
  player: PlayerId
  side: CoinSide
  /** What the player called, and whether the call matched; null for a coin flipped by hand, which nobody calls. */
  call: { side: CoinSide; won: boolean } | null
  why: string | null
}

/** One thing that stands over the table for a while. */
export type Moment = RevealMoment | RollMoment | CoinMoment

/** How long a reveal stands before it goes by itself, in ms; a click, Escape, Dismiss the viewer's next answer or a question for attackers or blockers ends it sooner. */
export const REVEAL_MS = 6000

/** How long a die stands: the roll takes `ROLL_TICKS` ticks, the result stays the rest of the time, in ms. */
export const ROLL_MS = 3600

/** What a moment stands at least, in ms, when the viewer answers a question under it: the die has landed, the names are read. */
export const LEAST_MS = 2000

/** How long a coin turns in the air before it lands, in ms; the moment stands `ROLL_MS` in all. */
export const COIN_FLIP_MS = 1000

/** The most moments on screen together; the oldest goes when a newer one comes. */
export const MOST_MOMENTS = 3

/** How long a moment stands, in ms. */
export const momentMs = (moment: Moment): number => (moment.kind === 'reveal' ? REVEAL_MS : ROLL_MS)

/** What `momentsOf` needs besides the events. */
export interface MomentInput {
  /** The log entries of one batch, with the cards its reveals showed. */
  entries: readonly LogEntry[]
  /** The entries before the batch: a spell that asked something began to resolve in them. */
  earlier?: readonly LogEntry[]
  /** The name of an object the table holds or held, or undefined. */
  nameOf(id: number): string | undefined
  /** The viewer's own seat, null for a spectator. */
  viewer: PlayerId | null
  /** The cards the viewer's own questions just showed them (`askedCards`). */
  asked?: ReadonlySet<ObjectId>
}

/** The cards a question lays before the viewer to choose from. */
export function askedCards(kind: DecisionKind | undefined): readonly ObjectId[] {
  return kind !== undefined && 'ChooseCards' in kind ? kind.ChooseCards.from : []
}

/** Whether every one of `cards` lies in the hand of `seat`, who holds them before their eyes already. */
const inHandOf = (cards: readonly ObjectView[], seat: PlayerId | null): boolean =>
  seat !== null && cards.every(({ zone }) => typeof zone === 'object' && 'Hand' in zone && zone.Hand === seat)

/** An event with a payload: the plain ones (`"DamageCleared"`) carry no card and no roll. */
type Payload = Exclude<Event, string>

const publicOf = (entry: LogEntry): Payload | null =>
  'Public' in entry.event && typeof entry.event.Public !== 'string' ? entry.event.Public : null

/** The sides of a die a public event rolled, with who rolled it and the face; null for any other event. */
function rollOf(event: Payload): { player: PlayerId; sides: number; result: number } | null {
  if ('DieRolled' in event) return event.DieRolled
  if ('ManualRolled' in event) {
    const { player, kind, result } = event.ManualRolled
    return 'Die' in kind ? { player, sides: kind.Die.sides, result } : null
  }
  return null
}

/** The coin a public event flipped, with who flipped it, the side and the call; null for any other event. */
function coinOf(event: Payload): Omit<CoinMoment, 'kind' | 'key' | 'why'> | null {
  if ('CoinFlipped' in event) {
    const { player, won, call, side, uncalled } = event.CoinFlipped
    return { player, side, call: uncalled === true ? null : { side: call, won } }
  }
  if ('ManualRolled' in event) {
    const { player, kind, result } = event.ManualRolled
    return 'Coin' in kind ? { player, side: result === 1 ? 'Heads' : 'Tails', call: null } : null
  }
  return null
}

/**
 * The moments of a batch, in the order of its events. A reveal is public (`Event::Revealed`), so every seat has one;
 * a look at a library (`LibraryLooked`) is the looker's alone and a hidden event names no card, so neither makes a
 * moment. A reveal whose cards the viewer's view never held makes none, nor does one of cards in the viewer's own hand: no
 * window covers their table to show them what they hold. The spell or ability that was resolving at the
 * event is the reason a line gives. Nor does one of the viewer's own cards that a question of theirs just showed them (what
 * they searched for, the card they explored): they chose what became of it a moment ago.
 */
export function momentsOf({ entries, earlier = [], nameOf, viewer, asked }: MomentInput): Moment[] {
  const contexts = eventContexts([...earlier, ...entries].map((entry) => entry.event)).slice(earlier.length)
  const moments: Moment[] = []
  entries.forEach((entry, index) => {
    const event = publicOf(entry)
    if (event === null) return
    const resolving = contexts[index]?.resolving
    const why = resolving === undefined ? null : (nameOf(resolving) ?? null)
    const key = `${entry.seq}`
    if ('Revealed' in event) {
      const cards = entry.seen ?? []
      const known = event.Revealed.player === viewer && cards.every(({ id }) => asked?.has(id) === true)
      if (cards.length > 0 && !known && !inHandOf(cards, viewer))
        moments.push({ kind: 'reveal', key, player: event.Revealed.player, cards, from: entry.seq, why })
      return
    }
    const coin = coinOf(event)
    if (coin !== null) {
      moments.push({ kind: 'coin', key, ...coin, why })
      return
    }
    const roll = rollOf(event)
    if (roll !== null && roll.sides >= 1 && Number.isInteger(roll.sides) && Number.isInteger(roll.result))
      moments.push({ kind: 'roll', key, ...roll, why })
  })
  return moments
}

/** Where a card went, in words; a card on its way to be cast stands on the stack for all to see. */
function placeWords(to: Zone): string {
  if (typeof to !== 'string')
    return 'Hand' in to
      ? 'went to hand'
      : 'Library' in to
        ? 'back in library'
        : 'Graveyard' in to
          ? 'went to graveyard'
          : 'to command zone'
  if (to === 'Exile') return 'exiled'
  return to === 'Stack' ? 'cast' : 'on the battlefield'
}

/**
 * What became of the revealed card `id` after the reveal of entry `seq`, by the public events since; null while it lies
 * where it was shown or has moved in secret.
 */
export function wentWords(log: readonly LogEntry[], seq: number, id: ObjectId): string | null {
  for (let index = log.length - 1; index >= 0; index -= 1) {
    const entry = log[index]
    if (entry === undefined || entry.seq <= seq) return null
    const event = publicOf(entry)
    if (event !== null && 'ZoneChanged' in event && event.ZoneChanged.object === id)
      return placeWords(event.ZoneChanged.to)
  }
  return null
}

/** Whether two reveals are one to the table: the same player's, by the same spell or ability ("each Merfolk explores"). */
const sameReveal = (one: Moment, other: RevealMoment): one is RevealMoment =>
  one.kind === 'reveal' && one.why !== null && one.why === other.why && one.player === other.player

/**
 * The moments left after `more` came: the newest `MOST_MOMENTS`. A reveal joins the standing one of the same player and
 * reason in one window, a card shown twice once, so an ability that reveals again and again covers the table once.
 */
export function withMoments(current: readonly Moment[], more: readonly Moment[]): Moment[] {
  let items = [...current]
  for (const moment of more) {
    const standing =
      moment.kind === 'reveal' ? items.find((one): one is RevealMoment => sameReveal(one, moment)) : undefined
    if (moment.kind !== 'reveal' || standing === undefined) {
      items.push(moment)
      continue
    }
    const shown = new Set(moment.cards.map(({ id }) => id))
    const cards = [...standing.cards.filter(({ id }) => !shown.has(id)), ...moment.cards]
    items = [...items.filter((one) => one !== standing), { ...moment, cards, from: standing.from }]
  }
  return items.slice(-MOST_MOMENTS)
}

/** The least and the most a revealed card's picture is wide, in px: as compact as the cards of the table. */
export const REVEAL_MIN_PX = 72
export const REVEAL_MAX_PX = 150
/** The most on a phone, whose window would cover an opponent's whole board. */
export const REVEAL_PHONE_MAX_PX = 96
/** Under this width a window is a phone's, in px. */
const PHONE_PX = 640

/** A card's height over its width. */
const ASPECT = 7 / 5

/** The share of the window's height a card may take, the gap between cards, and the room the panel and the page's margin keep at the sides, in px. */
const HEIGHT_SHARE = 0.27
/** The share when another moment (a die) stands beside the cards, so both fit above the hand. */
const CROWDED_HEIGHT_SHARE = 0.22
/** The line of name under a picture and the gap above it, in px. */
const CAPTION_PX = 20
const CARD_GAP_PX = 8
const SIDE_ROOM_PX = 56

/**
 * How wide the picture of each of `count` revealed cards is: as large as the window allows (a card and its name line at
 * most `HEIGHT_SHARE` of its height, and all the width the cards share), never over `REVEAL_MAX_PX` (`REVEAL_PHONE_MAX_PX` on a phone) and never under
 * `REVEAL_MIN_PX`, below which the tiles wrap and the list scrolls. With `crowded` (another moment stands with the
 * cards) they may take less of the height.
 */
export function revealWidth(
  count: number,
  window: { width: number; height: number },
  crowded = false,
): number {
  const n = Math.max(1, count)
  const byRow = (window.width - SIDE_ROOM_PX - CARD_GAP_PX * (n - 1)) / n
  const byHeight = (window.height * (crowded ? CROWDED_HEIGHT_SHARE : HEIGHT_SHARE) - CAPTION_PX) / ASPECT
  return Math.floor(
    Math.max(
      REVEAL_MIN_PX,
      Math.min(window.width < PHONE_PX ? REVEAL_PHONE_MAX_PX : REVEAL_MAX_PX, byRow, byHeight),
    ),
  )
}

/** The ticks a roll runs through before it lands, and how long each takes, in ms. */
export const ROLL_TICKS = 12
export const ROLL_TICK_MS = 75

/** A small deterministic generator, so a roll shows the same faces to every seat and in every test. */
function lcg(seed: number): () => number {
  let state = seed >>> 0 || 1
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    return state
  }
}

const seedOf = (key: string): number =>
  [...key].reduce((hash, char) => (Math.imul(hash, 31) + char.charCodeAt(0)) >>> 0, 7)

/**
 * The faces a die shows while it tumbles, ending on `result`: `ticks` numbers from 1 to `sides`, no two in a row the
 * same while the die has another face, the last one the result.
 */
export function rollFaces(sides: number, result: number, key: string, ticks = ROLL_TICKS): number[] {
  const next = lcg(seedOf(key))
  const faces: number[] = []
  for (let tick = 0; tick < ticks - 1; tick += 1) {
    let face = (next() % sides) + 1
    if (sides > 1 && face === faces.at(-1)) face = (face % sides) + 1
    faces.push(face)
  }
  if (sides > 1 && faces.at(-1) === result) faces[faces.length - 1] = (result % sides) + 1
  return [...faces, result]
}

/** The outline of a die, by its number of sides: a polygon for the dice of a game, a circle for any other. */
export type DieShape = 'triangle' | 'square' | 'diamond' | 'kite' | 'pentagon' | 'hexagon' | 'circle'

/** The shape of a die of `sides` faces (d4 a triangle, d6 a square, d8 a diamond, d10 a kite, d12 a pentagon, d20 a hexagon). */
export function dieShape(sides: number): DieShape {
  const shapes: Record<number, DieShape> = {
    4: 'triangle',
    6: 'square',
    8: 'diamond',
    10: 'kite',
    12: 'pentagon',
    20: 'hexagon',
  }
  return shapes[sides] ?? 'circle'
}

/** The points of a regular polygon of `n` corners in a 100 by 100 box, the first at the top, rounded to a tenth. */
function polygon(n: number, turn = 0): string {
  return Array.from({ length: n }, (_, corner) => {
    const angle = ((corner / n) * 360 - 90 + turn) * (Math.PI / 180)
    return `${(50 + 46 * Math.cos(angle)).toFixed(1)},${(50 + 46 * Math.sin(angle)).toFixed(1)}`
  }).join(' ')
}

/** The `points` of a die's outline in a 100 by 100 box; null for a circle. */
export function diePoints(shape: DieShape): string | null {
  switch (shape) {
    case 'triangle':
      return '50,6 95,90 5,90'
    case 'square':
      return '8,8 92,8 92,92 8,92'
    case 'diamond':
      return polygon(4)
    case 'kite':
      return '50,4 92,40 50,96 8,40'
    case 'pentagon':
      return polygon(5)
    case 'hexagon':
      return polygon(6, 30)
    case 'circle':
      return null
  }
}
