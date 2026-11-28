import type { Target } from './anchors'
import { useLayoutEffect, useState } from 'react'
import { POINTER_PX, pointerBox, pointerChoices } from './coachPlace'
import type { PointerPlace } from './coachPlace'
import type { Box } from './resolve'
import './coach.css'

/** The scrim over the table with a hole at each lit box; it takes no pointer. */
function Scrim({ holes, size }: { holes: readonly Box[]; size: { width: number; height: number } }) {
  const path = [
    `M0 0H${size.width}V${size.height}H0Z`,
    ...holes.map((box) => `M${box.x} ${box.y}v${box.height}h${box.width}v${-box.height}Z`),
  ].join('')
  return (
    <svg aria-hidden="true" className="pointer-events-none fixed inset-0 size-full" data-slot="coach-scrim">
      <path d={path} fillRule="evenodd" className="fill-scrim opacity-60" />
    </svg>
  )
}

const meets = (a: Box, b: DOMRect): boolean =>
  a.x < b.right && b.left < a.x + a.width && a.y < b.bottom && b.top < a.y + a.height

/** Whether page text lies in `box` where it shows: the topmost element under it, past the coach's own layer. */
function textUnder(box: Box): boolean {
  if (typeof document.elementsFromPoint !== 'function') return false
  const points: [number, number][] = [
    [box.x + box.width / 2, box.y + box.height / 2],
    [box.x + 2, box.y + 2],
    [box.x + box.width - 2, box.y + 2],
    [box.x + 2, box.y + box.height - 2],
    [box.x + box.width - 2, box.y + box.height - 2],
  ]
  return points.some(([x, y]) => {
    const top = document.elementsFromPoint(x, y).find((each) => each.closest('[data-coach-layer]') === null)
    if (top === undefined) return false
    const walker = document.createTreeWalker(top, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      if ((node.textContent ?? '').trim() === '') continue
      const range = document.createRange()
      range.selectNodeContents(node)
      if ([...range.getClientRects()].some((rect) => rect.width > 0 && meets(box, rect))) return true
    }
    return false
  })
}

/** The first of `choices` that covers no text of the page, else the first. */
function usePointer(choices: readonly PointerPlace[]): PointerPlace | null {
  const key = JSON.stringify(choices)
  const [picked, setPicked] = useState(0)
  useLayoutEffect(() => {
    const free = choices.findIndex((each) => !textUnder(pointerBox(each)))
    setPicked(free < 0 ? 0 : free)
    // The choices are read by their key: a new array of the same places measures nothing anew.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key])
  return choices[picked] ?? choices[0] ?? null
}

/**
 * The coach's light: the scrim with its holes, a ring on each lit box and the pointer that bobs toward the first, from
 * the side that faces the coach card where that covers no text (`pointerChoices`).
 */
export function Light({
  rings,
  targets,
  size,
  card = null,
}: {
  rings: readonly Box[]
  /** The target of each ring, which keys it. */
  targets: readonly Target[]
  size: { width: number; height: number }
  /** The coach card's box, which the pointer stands toward. */
  card?: Box | null
}) {
  const first = rings[0]
  const pointer = usePointer(first === undefined ? [] : pointerChoices(first, card))
  return (
    <>
      <Scrim holes={rings} size={size} />
      {rings.map((ring, at) => (
        <div
          key={`${targets[at] ?? at}`}
          aria-hidden="true"
          data-slot="coach-ring"
          className="coach-ring pointer-events-none fixed rounded-lg"
          style={{ left: ring.x, top: ring.y, width: ring.width, height: ring.height }}
        />
      ))}
      {pointer === null ? null : (
        <div
          aria-hidden="true"
          data-slot="coach-pointer"
          data-side={pointer.side}
          className="coach-pointer pointer-events-none fixed size-0"
          style={{ left: pointer.x - 8, top: pointer.y - POINTER_PX / 2 }}
        />
      )}
    </>
  )
}
