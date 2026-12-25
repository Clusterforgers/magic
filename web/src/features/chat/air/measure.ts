/** Reads from the page where a person of the chat has room (`place.ts`). */
import type { ChatWho } from '@/protocol/generated'
import { barRoom, EDGE_PX, LEAST_PX, LINE_PX, nameRoom } from './place'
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
