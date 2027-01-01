import { useEffect, useState } from 'react'
import type { RefObject } from 'react'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { cn } from '@/lib/utils'
import { HAND_TUCK_LEAST_PX } from './handFit'

/** How many cards of a hand that scrolls stand past each edge of its line. */
interface Past {
  left: number
  right: number
}

const NONE: Past = { left: 0, right: 0 }

/** Cards of which less than half a finger's area shows count as past the edge: their names cannot be read there. */
const SHOWS_PX = HAND_TUCK_LEAST_PX / 2

/** Counts the cards past the edges of `line` from the boxes on screen. */
export function pastEdges(line: HTMLElement): Past {
  const box = line.getBoundingClientRect()
  let left = 0
  let right = 0
  for (const card of line.children) {
    const own = card.getBoundingClientRect()
    if (own.width === 0) continue
    if (own.left > box.right - SHOWS_PX) right += 1
    else if (own.right < box.left + SHOWS_PX) left += 1
  }
  return { left, right }
}

/**
 * "+1" at the edge of a hand that runs past it: how many cards stand there, and a press that brings them into view. The
 * cards overlap, so a cut-off one looks like the last. For the finger alone: the keys and a screen reader walk the whole
 * hand, which scrolls with them. `zone` holds the hand's line; `count` is its number of cards.
 */
export function HandMore({ zone, count }: { zone: RefObject<HTMLElement | null>; count: number }) {
  const [past, setPast] = useState(NONE)
  useEffect(() => {
    const line = lineOf(zone.current)
    if (line === null) return undefined
    const measure = (): void => {
      const next = pastEdges(line)
      setPast((was) => (was.left === next.left && was.right === next.right ? was : next))
    }
    measure()
    line.addEventListener('scroll', measure, { passive: true })
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure)
    observer?.observe(line)
    return () => {
      line.removeEventListener('scroll', measure)
      observer?.disconnect()
    }
  }, [zone, count])
  const show = (way: -1 | 1): void => {
    const line = lineOf(zone.current)
    if (line === null) return
    const still = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true
    line.scrollBy({ left: way * line.clientWidth, behavior: still ? 'auto' : 'smooth' })
  }
  return (
    <>
      {([-1, 1] as const).map((way) => {
        const cards = way < 0 ? past.left : past.right
        if (cards === 0) return null
        const Icon = way < 0 ? ChevronLeft : ChevronRight
        return (
          <button
            key={way}
            type="button"
            data-slot="hand-more"
            data-way={way < 0 ? 'left' : 'right'}
            aria-hidden="true"
            tabIndex={-1}
            onClick={() => show(way)}
            style={way < 0 ? { left: lineOf(zone.current)?.offsetLeft ?? 0 } : undefined}
            className={cn(
              // Over the art: under the name and the cost, above the power and toughness of the card it lies on.
              'absolute bottom-9.5 z-40 flex h-6 items-center gap-0.5 rounded-md border bg-background px-1.5 text-xs font-semibold tabular-nums hit-area',
              way < 0 ? 'flex-row-reverse' : 'right-0',
            )}
          >
            +{cards}
            <Icon aria-hidden="true" className="size-3.5" />
          </button>
        )
      })}
    </>
  )
}

/** The line of the hand in `zone`: the last fan, for the commanders' stands before it. */
function lineOf(zone: HTMLElement | null): HTMLElement | null {
  return [...(zone?.querySelectorAll<HTMLElement>('[data-slot="hand-fan"]') ?? [])].at(-1) ?? null
}
