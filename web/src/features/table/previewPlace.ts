/** Where the card preview stands: placed for its card, the window and what must stay in sight, and still from then on. */
import { useLayoutEffect, useMemo, useRef } from 'react'
import { anchorOf } from './preview'
import type { Anchor, PreviewTarget } from './preview'
import type { FitRoom, PreviewFit } from './previewFit'
import { fitClear, marksCovered } from './previewClear'
import type { ClearBox } from './previewClear'

/** The boxes of the cards on every battlefield, in window px. */
export function boardCardBoxes(): Anchor[] {
  return [...document.querySelectorAll('[data-battlefield-seat] [data-object-id]')].map(anchorOf)
}

const NO_ROOM: FitRoom = {}

/**
 * Where the preview of `target` stands (`fitClear`). A hovered card's panel looks for empty room beside the board's
 * cards, and stays there while it shows that card and no further mark comes under it, so it never jumps over the table as a
 * question closes. A pinned one is placed once for its card, window and `clear`, and lies over the boards, which
 * stay as they were: the next press outside closes it.
 */
export function usePreviewFit(
  target: PreviewTarget,
  clear: readonly ClearBox[],
  room: FitRoom = NO_ROOM,
): PreviewFit {
  const width = window.innerWidth
  const height = window.innerHeight
  const placed = useMemo(() => {
    if (!target.pinned) return null
    return fitClear(target.anchor, { width, height }, clear, boardCardBoxes(), room)
  }, [target, width, height, clear, room])
  const last = useRef<{
    target: PreviewTarget
    width: number
    height: number
    fit: PreviewFit
    covers: number
  } | null>(null)
  const was = last.current
  const stays =
    was !== null &&
    was.target === target &&
    was.width === width &&
    was.height === height &&
    marksCovered(was.fit, { width, height }, clear) <= was.covers
  const fit =
    placed ??
    (stays
      ? was.fit
      : fitClear(
          target.anchor,
          { width, height },
          clear,
          boardCardBoxes(),
          room.slim === true ? room : undefined,
        ))
  useLayoutEffect(() => {
    last.current = target.pinned
      ? null
      : { target, width, height, fit, covers: marksCovered(fit, { width, height }, clear) }
  })
  return fit
}
