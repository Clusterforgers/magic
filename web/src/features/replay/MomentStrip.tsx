/** The moments of a replay side by side, in the order they happened: a press shows one, the button beside it copies its link. */
import { CheckIcon, LinkIcon } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { seatHueStyle } from '@/features/table/PodParts'
import { copyText } from '@/lib/clipboard'
import { cn } from '@/lib/utils'
import type { PlayerId, ReplayMoment } from '@/protocol/generated'
import { MOMENT_ICON } from './momentWords'
import { turnAt } from './outline'
import type { Outline } from './outline'

const COPIED_MS = 2500
const REFUSED_MS = 8000

interface MomentStripProps {
  outline: Outline
  /** The moment the table shows now. */
  now: ReplayMoment | undefined
  nameOf: (seat: PlayerId) => string
  textOf: (moment: ReplayMoment) => string
  /** The full address that opens at a moment. */
  linkOf: (moment: ReplayMoment) => string
  onMoment: (moment: ReplayMoment) => void
}

export function MomentStrip({ outline, now, nameOf, textOf, linkOf, onMoment }: MomentStripProps) {
  const list = useRef<HTMLOListElement>(null)
  const [copied, setCopied] = useState<{ moment: ReplayMoment; done: boolean } | null>(null)
  useEffect(() => {
    if (copied === null) return undefined
    const timer = window.setTimeout(() => setCopied(null), copied.done ? COPIED_MS : REFUSED_MS)
    return () => window.clearTimeout(timer)
  }, [copied])
  const at = now === undefined ? -1 : outline.moments.indexOf(now)
  // The strip alone moves: `scrollIntoView` would move the table as well.
  useEffect(() => {
    const box = list.current
    const item = box?.children[at]
    if (box === null || !(item instanceof HTMLElement)) return
    const room = (box.clientWidth - item.offsetWidth) / 2
    const still = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? true
    box.scrollTo?.({ left: item.offsetLeft - Math.max(0, room), behavior: still ? 'auto' : 'smooth' })
  }, [at])
  return (
    <>
      <ol
        ref={list}
        aria-label="Moments"
        data-slot="replay-moments"
        onWheel={(event) => {
          // A wheel turns one way and nothing else here scrolls.
          if (event.deltaX === 0) event.currentTarget.scrollLeft += event.deltaY
        }}
        onFocus={({ target }) => {
          // A browser leaves a control the row cuts in half where it is; a press keeps its place under the pointer.
          if (target.matches(':focus-visible'))
            target.closest('li')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
        }}
        className="relative flex min-w-0 flex-1 gap-1.5 overflow-x-auto overscroll-x-contain [scrollbar-width:none]"
      >
        {outline.moments.map((moment, place) => {
          const Icon = MOMENT_ICON[moment.kind]
          const words = textOf(moment)
          const turn = turnAt(outline.turns, moment.to)
          const done = copied?.moment === moment ? copied.done : null
          return (
            <li
              key={`${moment.kind}-${moment.to}-${moment.against ?? ''}`}
              style={seatHueStyle(moment.seat)}
              data-now={place === at || undefined}
              className="replay-moment flex shrink-0 items-stretch rounded-md border bg-card"
            >
              <button
                type="button"
                aria-current={place === at ? 'step' : undefined}
                onClick={() => onMoment(moment)}
                className="flex h-10 items-center gap-2 rounded-l-md pr-1 pl-2 text-left hover:bg-accent focus-visible:-outline-offset-2 pointer-coarse:h-11"
              >
                <Icon aria-hidden="true" className="replay-moment-icon size-4 shrink-0" />
                <span className="grid leading-tight">
                  <span className="text-sm font-medium whitespace-nowrap">{words}</span>
                  <span className="text-xs whitespace-nowrap text-muted-foreground">
                    {turn === undefined ? 'Before turn 1' : `Turn ${turn.turn}, ${nameOf(turn.seat)}`}
                  </span>
                </span>
              </button>
              <button
                type="button"
                title="Copy link to this moment"
                aria-label={`Copy link to this moment: ${words}`}
                onClick={() => {
                  void copyText(linkOf(moment)).then((ok) => setCopied({ moment, done: ok }))
                }}
                className={cn(
                  'flex w-8 items-center justify-center rounded-r-md text-muted-foreground hover:bg-accent hover:text-foreground',
                  'focus-visible:-outline-offset-2 pointer-coarse:w-11',
                )}
              >
                {done === true ? (
                  <CheckIcon aria-hidden="true" className="size-4 text-success" />
                ) : (
                  <LinkIcon aria-hidden="true" className="size-4" />
                )}
              </button>
            </li>
          )
        })}
      </ol>
      <span
        role="status"
        className={
          copied?.done === false
            ? 'absolute right-2 bottom-full z-20 mb-1 max-w-[calc(100%-1rem)] rounded-lg border bg-popover p-3 text-sm text-popover-foreground shadow-e2'
            : 'sr-only'
        }
      >
        {copied === null
          ? null
          : copied.done
            ? 'Link copied.'
            : 'The browser would not copy. Go to the moment and copy the address of the page.'}
      </span>
    </>
  )
}
