/**
 * The box at the card (`docs/ui-design.md`, Where a step stands): which questions of an announcement open beside the
 * card that asks, which element of the table is that card, and where the box goes. Pure but for `cardElement`.
 */
import type { ObjectId } from '@/protocol/generated'

/** What is asked beside the card: how a spell or an ability is used, before the table is needed. */
const AT_CARD: ReadonlySet<string> = new Set(['ChooseOption', 'ChooseCosts', 'ChooseMode', 'ChooseNumber'])

/** Whether a question of `kind` opens at its card: one of an announcement, which is what can be taken back. */
export function askedAtCard(kind: string, options: unknown): boolean {
  return (
    AT_CARD.has(kind) &&
    typeof options === 'object' &&
    options !== null &&
    'can_cancel' in options &&
    options.can_cancel === true
  )
}

/** The card `id` as the table draws it, in the hand or on a board; null where it is not on screen. */
export function cardElement(id: ObjectId): HTMLElement | null {
  for (const area of ['hand', 'own', 'opponents']) {
    const found = document.querySelector<HTMLElement>(`[data-area="${area}"] button[data-object-id="${id}"]`)
    const box = found?.getBoundingClientRect()
    if (found !== null && box !== undefined && box.width > 0 && box.height > 0) return found
  }
  return null
}

/** The permanents on screen that the question marks: a press on one answers it as well. */
export const markedCards = (): HTMLElement[] =>
  ['own', 'opponents'].flatMap((area) => [
    ...document.querySelectorAll<HTMLElement>(
      `[data-area="${area}"] :is([data-highlight="legal"],[data-highlight="selected"])`,
    ),
  ])

/** A box on the screen, in px. */
export interface Rect {
  left: number
  top: number
  right: number
  bottom: number
}

/**
 * Where `card` stands once nothing of it moves any more. A hand card rises under the pointer and lies down again as it
 * leaves, so its place is all the room it takes either way, read off its slot, which stays put; a card that slides or
 * grows is read where it ends.
 */
export function restingRect(card: Element): Rect {
  const slot = card.closest<HTMLElement>('[data-slot="hand-slot"]')
  const held: { animation: Animation; at: Animation['currentTime'] }[] = []
  for (let part: Element | null = slot ?? card; part !== null; part = part.parentElement) {
    for (const animation of part.getAnimations?.() ?? []) {
      const end = animation.effect?.getComputedTiming().endTime
      if (animation.playState !== 'running' || typeof end !== 'number' || !Number.isFinite(end)) continue
      held.push({ animation, at: animation.currentTime })
      // Just before its end, which would finish it.
      animation.currentTime = Math.max(0, end - 0.01)
    }
  }
  const at = (slot ?? card).getBoundingClientRect()
  for (const { animation, at: time } of held) animation.currentTime = time
  const { left, right, top } = at
  if (slot === null) return { left, right, top, bottom: at.bottom }
  const lift =
    slot.dataset['lifts'] === undefined
      ? 0
      : Number.parseFloat(getComputedStyle(slot).getPropertyValue('--hand-lift')) || 0
  const height = card instanceof HTMLElement ? card.offsetHeight : at.height
  return { left, right, top: top - lift, bottom: top + height }
}

/** The space between the box and its card, and between the box and the window's edges, in px. */
const GAP = 8

/** The part of `a` that lies under `b`, in square px. */
const shared = (a: Rect, b: Rect): number =>
  Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) *
  Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top))

/**
 * Where a box of `size` goes for `card`: over a card at the foot of the window (centred, else flush with an edge of it), else beside it, right before left, then
 * over and under it; the first place that covers neither the card nor `clear` (the pass buttons), else the one that
 * covers least. It always lies inside the window. `targets` are cards a press on which answers as well: where no such
 * place is off them, the box goes to the nearest one that covers the least of them.
 */
export function boxPlace(
  card: Rect,
  size: { width: number; height: number },
  view: { width: number; height: number },
  clear: readonly Rect[] = [],
  targets: readonly Rect[] = [],
): { left: number; top: number } {
  const middle = (card.left + card.right - size.width) / 2
  const level = (card.top + card.bottom - size.height) / 2
  const over = { left: middle, top: card.top - GAP - size.height }
  // Over the card still, flush with its right or left edge: clear of a neighbour the middle would touch.
  const overLeft = { left: card.right - size.width, top: over.top }
  const overRight = { left: card.left, top: over.top }
  const under = { left: middle, top: card.bottom + GAP }
  const right = { left: card.right + GAP, top: level }
  const left = { left: card.left - GAP - size.width, top: level }
  // A card whose foot reaches the last fifth of the window is a hand card.
  const places =
    card.bottom > view.height * 0.8
      ? [over, overLeft, overRight, right, left, under]
      : [right, left, over, under]
  const fit = (at: number, extent: number, room: number): number =>
    Math.max(GAP, Math.min(at, room - extent - GAP))
  const fitted = ({ left, top }: { left: number; top: number }): { left: number; top: number } => ({
    left: fit(left, size.width, view.width),
    top: fit(top, size.height, view.height),
  })
  const covers = (at: { left: number; top: number }, rects: readonly Rect[]): number => {
    const box = { ...at, right: at.left + size.width, bottom: at.top + size.height }
    return rects.reduce((sum, rect) => sum + shared(box, rect), 0)
  }
  const near = places.map(fitted)
  const free = near.find((at) => covers(at, [card, ...clear, ...targets]) === 0)
  if (free !== undefined) return free
  const least = <T>(all: readonly T[], of: (one: T) => readonly number[]): T | undefined =>
    all.reduce<T | undefined>((best, one) => {
      if (best === undefined) return one
      const [now, held] = [of(one), of(best)]
      const at = now.findIndex((value, place) => value !== held[place])
      return at !== -1 && (now[at] ?? 0) < (held[at] ?? 0) ? one : best
    }, undefined)
  const spots =
    targets.length === 0
      ? near
      : [
          ...near,
          // Beside a target and flush with the window's edges: wherever a place off the targets may begin.
          ...[
            GAP,
            view.width,
            ...targets.flatMap((one) => [one.left - GAP - size.width, one.right + GAP]),
          ].flatMap((x) =>
            [
              GAP,
              view.height,
              over.top,
              ...targets.flatMap((one) => [one.top - GAP - size.height, one.bottom + GAP]),
            ].map((y) => fitted({ left: x, top: y })),
          ),
        ]
  const away = (at: { left: number; top: number }): number =>
    Math.abs(at.left - middle) + Math.abs(at.top + size.height / 2 - (card.top + card.bottom) / 2)
  return (
    least(spots, (at) => [
      covers(at, targets),
      covers(at, [card, ...clear]),
      targets.length === 0 ? 0 : away(at),
    ]) ?? {
      left: GAP,
      top: GAP,
    }
  )
}
