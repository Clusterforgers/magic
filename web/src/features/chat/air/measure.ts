/** Reads from the page where a person of the chat has room (`place.ts`). */
import type { ChatWho } from '@/protocol/generated'
import { barRoom, EDGE_PX, holds, LEAST_PX, LINE_PX, nameRoom, podRoom } from './place'
import type { Room } from './place'

/** What stands in a pod or tile beside the name: figures, piles, chips and signs. */
const MARKS = 'button, [data-slot], [data-zone], svg'

const visible = (element: Element): boolean => {
  const { width, height, right, left } = element.getBoundingClientRect()
  return width > 0 && height > 0 && right > 0 && left < window.innerWidth
}

/** `room` unless something lies over `owner` there, such as an open sheet or a window with a question. */
export function uncovered(owner: Element, room: Room | null): Room | null {
  if (room === null || typeof document.elementsFromPoint !== 'function') return room
  // A bubble that stands there already is no cover of itself.
  const top = document
    .elementsFromPoint(room.left + 8, room.top + (room.lines * LINE_PX + EDGE_PX) / 2)
    .find((each) => each.closest('[data-slot="talk-layer"]') === null)
  return top === undefined || owner.contains(top) || top.contains(owner) ? room : null
}

/** The pod of `seat`, or its tile where the layout shows no pod. */
function podOf(table: Element, seat: number): Element | null {
  for (const at of [`[data-seat="${seat}"]`, `[data-seat-tile="${seat}"]`])
    for (const pod of table.querySelectorAll(at))
      if (pod.querySelector('[data-slot="name-plate"]') !== null && visible(pod)) return pod
  return null
}

// The signs in the name's own row give way for the moment; the figures, the piles and the cards never do.
function seatRoom(table: Element, seat: number): Room | null {
  const pod = podOf(table, seat)
  const plate = pod?.querySelector('[data-slot="name-plate"]')
  if (pod === null || plate === null || plate === undefined) return null
  const names = plate.closest('[data-slot="pod-name"], [data-slot="tile-name-row"]') ?? plate
  const marks = [...pod.querySelectorAll(MARKS)]
    .filter((mark) => !mark.contains(plate) && !names.contains(mark))
    .map((mark) => mark.getBoundingClientRect())
    .filter((box) => box.width > 0)
  return uncovered(pod, nameRoom(plate.getBoundingClientRect(), marks, pod.getBoundingClientRect()))
}

/** A narrower stretch of the reader's own pod is no better than the name. */
const OWN_LEAST_PX = 150

/** A window this narrow is a phone held upright. */
const PHONE_PX = 640

/** The free part of the reader's own pod, right over the hand they think about. */
function ownRoom(table: Element): Room | null {
  const pod = [...table.querySelectorAll('[data-seat][data-you="true"]')].find(visible)
  if (pod === undefined) return null
  const marks = [...pod.querySelectorAll(MARKS)]
    .map((mark) => mark.getBoundingClientRect())
    .filter((box) => box.width > 0)
  return uncovered(pod, podRoom(pod.getBoundingClientRect(), marks, OWN_LEAST_PX))
}

/** The room for a line of `letters` letters by `who`: on a phone the reader's own pod where the name is too short for it. */
export function wordRoom(table: Element, who: ChatWho, letters: number, least: number): Room | null {
  const room = roomOf(table, who, least)
  if (window.innerWidth >= PHONE_PX || holds(room, letters)) return room
  const own = ownRoom(table)
  return own !== null && own.width * own.lines > (room === null ? 0 : room.width * room.lines) ? own : room
}

/** The room of `who` on `table`: a player's on their name, a watcher's in the free part of the top bar. */
export function roomOf(table: Element, who: ChatWho, least = LEAST_PX): Room | null {
  if (who !== 'Gone' && 'Seat' in who) return seatRoom(table, who.Seat)
  const bar = table.querySelector('[data-region="bar"]')
  if (bar === null) return null
  // The room kept for the turn's banner is free until the banner stands in it.
  const marks = [...bar.children]
    .filter((child) => child.getAttribute('data-slot') !== 'turn-banner-room')
    .map((child) => child.getBoundingClientRect())
  return uncovered(bar, barRoom(bar.getBoundingClientRect(), marks, least))
}
