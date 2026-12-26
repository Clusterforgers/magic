/** Draws the reactions to the table into a layer, without React: a burst costs a few elements and no redraw. */
import { seatHue } from '@/features/table/podFigures'
import { watches } from '@/play/talk'
import type { TableReaction } from '@/play/talk'
import type { ChatWho } from '@/protocol/generated'
import { roomOf, uncovered } from './measure'
import { BUBBLE_PX, EDGE_PX, LINE_PX } from './place'
import type { Room } from './place'

/** How long a reaction stays, in ms. */
export const REACTION_MS = 3500

/** The side of a reaction, in px. */
export const REACTION_PX = 26

/** How many of one person stand beside each other; the next takes the place of their oldest. */
export const EACH_AT_ONCE = 4

/** How many stand on the table at once; more are not drawn. */
export const ALL_AT_ONCE = 24

/** How long a measured place counts, in ms: a burst reads the layout once. */
const PLACE_MS = 1000

/** The height of a room of one line, in px. */
const LINE_HEIGHT = LINE_PX + EDGE_PX

/** The room a named reaction takes: a watcher has no name on the table, so it says who. */
const NAMED_PX = 112

const pitchOf = (who: ChatWho, room: Room): number =>
  watches(who) && room.width >= NAMED_PX ? NAMED_PX : REACTION_PX

/** Whose place a reaction or a bubble takes: a player's own, or the one all watchers share. */
export const keyOf = (who: ChatWho): string => (who !== 'Gone' && 'Seat' in who ? `s${who.Seat}` : 'watching')

/** The small picture of the spell `object` on the stack, whose name beside it stays free; null where none is drawn. */
function spellRoom(table: Element, object: number): Room | null {
  const chip = table.querySelector(`[data-stack-chip="${object}"]`)
  const box = (chip?.querySelector('[data-slot="chip-art"]') ?? chip)?.getBoundingClientRect()
  if (chip === null || box === undefined || box.width === 0) return null
  const top = (box.top + box.bottom - LINE_HEIGHT) / 2
  const left = (box.left + box.right - REACTION_PX) / 2
  return uncovered(chip, { left, top, width: REACTION_PX, lines: 1 })
}

/** Shows reactions in `layer` over `table`. */
export class ReactionAir {
  private places = new Map<string, { room: Room | null; at: number }>()
  private shown = new Map<string, HTMLElement[]>()
  private count = 0

  private readonly table: Element
  private readonly layer: HTMLElement
  private readonly still: () => boolean
  private readonly now: () => number

  constructor(
    table: Element,
    layer: HTMLElement,
    still: () => boolean,
    now: () => number = () => performance.now(),
  ) {
    this.table = table
    this.layer = layer
    this.still = still
    this.now = now
  }

  /** Draws `reaction` at its sender and at the spell it is about, where they have room and the table is not full. */
  show(reaction: TableReaction): void {
    this.put(keyOf(reaction.by.who), reaction)
    if (reaction.about !== undefined) this.put(`o${reaction.about}`, reaction)
  }

  /** Takes everything away. */
  clear(): void {
    for (const [key, all] of this.shown) for (const each of [...all]) this.drop(key, each)
  }

  private put(key: string, reaction: TableReaction): void {
    const room = this.place(key, reaction)
    if (room === null) return
    const mine = this.shown.get(key) ?? []
    const wide = pitchOf(reaction.by.who, room)
    const most = Math.max(1, Math.min(EACH_AT_ONCE, Math.floor(room.width / wide)))
    if (mine.length >= most) this.drop(key, mine[0])
    else if (this.count >= ALL_AT_ONCE) return
    this.draw(key, room, most, wide, reaction)
  }

  private place(key: string, { by, about }: TableReaction): Room | null {
    const at = this.now()
    const known = this.places.get(key)
    if (known !== undefined && at - known.at < PLACE_MS) return known.room
    const room =
      key.startsWith('o') && about !== undefined
        ? spellRoom(this.table, about)
        : this.beside(key, roomOf(this.table, by.who, REACTION_PX))
    this.places.set(key, { room, at })
    return room
  }

  /** What the sender's bubble leaves of `room`: the stretch after it, or its last corner. */
  private beside(key: string, room: Room | null): Room | null {
    const bubble = this.layer.parentElement?.querySelector(`[data-slot="talk-bubble"][data-of="${key}"]`)
    if (room === null || bubble === null || bubble === undefined) return room
    const end = room.left + Math.min(room.width, BUBBLE_PX)
    const left = Math.min(bubble.getBoundingClientRect().right + 2, end - REACTION_PX)
    return { ...room, left, width: end - left }
  }

  private draw(key: string, room: Room, most: number, wide: number, { emoji, by }: TableReaction): void {
    const mine = this.shown.get(key) ?? []
    const taken = new Set(mine.map((each) => each.dataset.slotAt))
    let slot = 0
    while (taken.has(String(slot)) && slot < most - 1) slot += 1
    const mark = document.createElement('span')
    mark.dataset.slot = 'table-reaction'
    mark.dataset.slotAt = String(slot)
    mark.textContent = emoji
    mark.className = 'talk-reaction'
    if (by.who !== 'Gone' && 'Seat' in by.who)
      mark.style.setProperty('--seat-hue', String(seatHue(by.who.Seat)))
    if (wide === NAMED_PX) mark.dataset.by = by.name
    // From the far end of the room, so the name, and a short bubble over it, stay readable.
    const end = room.left + Math.min(room.width, BUBBLE_PX)
    mark.style.left = `${end - (slot + 1) * wide}px`
    mark.style.top = `${room.top + (room.lines * LINE_PX + EDGE_PX - REACTION_PX) / 2}px`
    this.layer.append(mark)
    this.shown.set(key, [...mine, mark])
    this.count += 1
    if (!this.still() && typeof mark.animate === 'function')
      mark.animate(
        [
          { opacity: 0, transform: 'translateY(6px) scale(0.6)' },
          { opacity: 1, transform: 'translateY(0) scale(1.1)', offset: 0.1 },
          { opacity: 1, transform: 'translateY(0) scale(1)', offset: 0.75 },
          { opacity: 0, transform: 'translateY(-6px) scale(1)' },
        ],
        { duration: REACTION_MS, easing: 'ease-out', fill: 'both' },
      )
    setTimeout(() => this.drop(key, mark), REACTION_MS)
  }

  private drop(key: string, mark: HTMLElement | undefined): void {
    const mine = this.shown.get(key)
    if (mark === undefined || mine?.includes(mark) !== true) return
    mark.remove()
    this.count -= 1
    this.shown.set(
      key,
      mine.filter((each) => each !== mark),
    )
  }
}
