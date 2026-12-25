/**
 * The other cards a card stands for or holds, as tiles of its preview (pure): the cards merged into it, the card a copy is
 * printed as, what it hangs on or is paired with, what hangs on it, the cards it exiled and the permanent chosen for it.
 */
import type { CardIdentity, MergedCardView, ObjectId, ObjectView, PlayerId } from '@/protocol/generated'
import { attachesOf, itemsOf } from './attachMarks'
import type { SeatNamer } from './names'

/** What the tile is about, in the order the tiles stand. */
export type HoldKind = 'merged' | 'printed' | 'host' | 'exiled' | 'chosen' | 'attached' | 'paired'

/** One other card and what ties it to the card shown. */
export interface Hold {
  key: string
  kind: HoldKind
  /** The card's name; "A face-down card" for one the viewer may not look at, a player's for what enchants them. */
  name: string
  /** What ties it to the card shown: "On top", "Under it", "Attached to", "Exiled with it". */
  place: string
  /** What it gives or what becomes of it, in a few words; empty when there is nothing to add. */
  gives: string
  /** The printed card, for its picture and text. */
  identity?: CardIdentity | undefined
  /** The object it is on the table or in exile. */
  id?: ObjectId | undefined
}

/** What the tiles need to know besides the card. */
export interface HoldContext {
  name: SeatNamer
  /** The seat that looks, addressed as "you"; null for a spectator. */
  viewer: PlayerId | null
  /** An object by its id, as the viewer sees it. */
  card: (id: ObjectId) => ObjectView | undefined
}

const HIDDEN = 'A face-down card'

const cards = (object: ObjectView): readonly MergedCardView[] =>
  (object.merged?.length ?? 0) > 1 ? (object.merged ?? []) : []

/**
 * The cards of a merged permanent from the top down. The top card of a mutated creature gives all but the other cards'
 * abilities (CR 702.140, 729); the two of a melded card give their place to it.
 */
function merged(object: ObjectView): Hold[] {
  const all = cards(object)
  const melded = object.copy === undefined && all.every((card) => card.name !== object.name)
  return all.map((card, at) => ({
    key: `merged:${card.id}`,
    kind: 'merged',
    name: card.name,
    place: melded ? 'Melded' : at === 0 ? 'On top' : 'Under it',
    gives: melded ? `half of ${object.name}` : at === 0 ? 'name, type and size' : 'its abilities',
    identity: card.identity,
  }))
}

function printed(object: ObjectView): Hold[] {
  const name = object.copy?.printed
  if (name === undefined) return []
  return [
    {
      key: 'printed',
      kind: 'printed',
      name,
      place: 'Printed as',
      gives: 'a copy now',
      identity: object.copy?.printed_identity,
    },
  ]
}

/** What `attachment` gives its host, the player it keeps the host from named. */
function given(attachment: ObjectView, at: HoldContext): string {
  const { controller } = attachment
  const whom = controller === at.viewer ? 'you' : at.name(controller)
  return itemsOf(attachment.gives)
    .map((item) => item.words.replace(/\bits controller\b/, whom))
    .join(', ')
}

function tile(kind: HoldKind, id: ObjectId, place: string, gives: string, at: HoldContext): Hold {
  const card = at.card(id)
  const name = card === undefined || card.name === '' ? HIDDEN : card.name
  return { key: `${kind}:${id}`, kind, name, place, gives, identity: card?.identity, id }
}

function hosts(object: ObjectView, at: HoldContext): Hold[] {
  if (object.attached_to !== undefined)
    return [tile('host', object.attached_to, 'Attached to', given(object, at), at)]
  if (object.attached_player === undefined) return []
  const seat = object.attached_player
  return [
    {
      key: `host:p${seat}`,
      kind: 'host',
      name: seat === at.viewer ? 'You' : at.name(seat),
      place: 'Enchants',
      gives: given(object, at),
    },
  ]
}

function attached(object: ObjectView, at: HoldContext): Hold[] {
  const on = (object.attachments ?? []).flatMap((id) => at.card(id) ?? [])
  return attachesOf(object, on).map((attach) => {
    const place =
      attach.foreign === undefined
        ? 'Attached'
        : `Attached by ${attach.foreign === at.viewer ? 'you' : at.name(attach.foreign)}`
    const card = at.card(attach.id)
    return tile('attached', attach.id, place, card === undefined ? '' : given(card, at), at)
  })
}

function exiled(object: ObjectView, at: HoldContext): Hold[] {
  return (object.exiled_with ?? []).map((id) => {
    const back = at.card(id)?.exiled_until === object.id
    return tile('exiled', id, 'Exiled with it', back ? 'comes back when this leaves' : '', at)
  })
}

/** Every other card `object` holds or stands for, what it is made of first; none for an ordinary card. */
export function holdsOf(object: ObjectView, at: HoldContext): Hold[] {
  return [
    ...merged(object),
    ...printed(object),
    ...hosts(object, at),
    ...exiled(object, at),
    ...(object.chosen_object === undefined
      ? []
      : [tile('chosen', object.chosen_object, 'Chosen for it', '', at)]),
    ...attached(object, at),
    ...(object.paired_with === undefined ? [] : [tile('paired', object.paired_with, 'Paired with', '', at)]),
  ]
}

/** Every object `holdsOf` reads by its id. */
export function heldIds(object: ObjectView): ObjectId[] {
  return [
    ...(object.exiled_with ?? []),
    ...(object.attachments ?? []),
    ...[object.attached_to, object.chosen_object, object.paired_with].flatMap((id) => id ?? []),
  ]
}

/** The name over the tiles: a merged permanent counts its cards, the rest say it by themselves. */
export function holdsTitle(holds: readonly Hold[]): string | null {
  const parts = holds.filter((hold) => hold.kind === 'merged').length
  return parts > 0 && parts === holds.length ? `${parts} cards in one` : null
}

/** The most tiles that stand with their pictures under a hovered card; more are lines, so the card stays in sight. */
export const MOST_PICTURES = 2
/** The most lines under a hovered card; a pinned one lists every card. */
export const MOST_LINES = 5

/** The one line of a tile without its picture: "Attached: Rancor, +2/+0, trample". */
export function holdLine(hold: Hold): string {
  return `${hold.place}: ${hold.name}${hold.gives === '' ? '' : `, ${hold.gives}`}`
}
