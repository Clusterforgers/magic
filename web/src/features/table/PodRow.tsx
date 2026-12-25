/** One row of a pod: the chips that fit stand whole, a "+N" at its end counts the rest and opens the list of them all in words. */
import { useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode, RefObject } from 'react'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import type { CoachMark } from '@/features/learn/anchors'
import { cn } from '@/lib/utils'
import './podRow.css'
import { fitRow } from './rowFit'

/** The width kept for "+N" in px: `min-w-8`, a finger's 44 under a coarse pointer. */
const MORE_PX = 32
const MORE_COARSE_PX = 44
/** The gap between chips in px (`gap-1`). */
const GAP_PX = 4

/** The chips of a row: its children, those of a group that has no box of its own (`contents`) in its place. */
function chipsOf(row: Element): HTMLElement[] {
  return [...row.children].flatMap((child) =>
    !(child instanceof HTMLElement) ? [] : child.classList.contains('contents') ? chipsOf(child) : [child],
  )
}

/**
 * Hides the chips of `row` that its width does not hold whole (`data-past`) and counts them; before that a chip with a
 * shorter form (`data-terse`) takes it (`data-short`, `podRow.css`). It measures again whenever
 * the row or any chip in it changes its size and whenever chips come, go or change their words, before the next paint.
 */
function useRowFit(row: RefObject<HTMLElement | null>): number {
  const [more, setMore] = useState(0)
  useLayoutEffect(() => {
    const element = row.current
    if (element === null) return
    const fit = (): void => {
      const chips = chipsOf(element)
      for (const chip of chips) {
        delete chip.dataset['past']
        delete chip.dataset['short']
      }
      // While it is measured no chip grows into the row's spare room.
      element.dataset['measuring'] = ''
      const zoom = zoomOf(element)
      const widthOf = (chip: HTMLElement): number => Math.ceil(chip.getBoundingClientRect().width / zoom)
      const room = element.clientWidth
      // No layout (a test, a hidden table): every chip stands.
      const drawn = room === 0 ? [] : chips.filter((chip) => chip.offsetWidth > 1)
      const widths = drawn.map(widthOf)
      const over = widths.reduce((sum, width) => sum + width + GAP_PX, -GAP_PX) > room
      const terse = over ? drawn.filter((chip) => chip.dataset['terse'] !== undefined) : []
      for (const chip of terse) chip.dataset['short'] = ''
      const shorts = new Map(terse.map((chip) => [chip, widthOf(chip)]))
      for (const chip of terse) delete chip.dataset['short']
      const coarse = over && window.matchMedia('(pointer: coarse)').matches
      const found = fitRow(
        drawn.map((chip, at) => {
          const short = shorts.get(chip)
          return {
            width: widths[at] ?? 0,
            ...(short === undefined ? {} : { short }),
            give: Number(chip.dataset['give'] ?? 0),
            empty: chip.dataset['none'] !== undefined,
          }
        }),
        room,
        GAP_PX,
        coarse ? MORE_COARSE_PX : MORE_PX,
      )
      delete element.dataset['measuring']
      element.toggleAttribute('data-more', found.more > 0)
      drawn.forEach((chip, at) => {
        if (found.kept[at] !== true) chip.dataset['past'] = ''
        if (found.short[at] === true) chip.dataset['short'] = ''
      })
      setMore(found.more)
    }
    const sizes = typeof ResizeObserver === 'function' ? new ResizeObserver(fit) : null
    const watch = (): void => {
      sizes?.disconnect()
      sizes?.observe(element)
      for (const chip of chipsOf(element)) sizes?.observe(chip)
      fit()
    }
    watch()
    const changes = typeof MutationObserver === 'function' ? new MutationObserver(watch) : null
    changes?.observe(element, { childList: true, characterData: true, subtree: true })
    return () => {
      sizes?.disconnect()
      changes?.disconnect()
    }
  }, [row])
  return more
}

/** How many times its own px a pod is drawn on a large screen (`pod-zoom`), which its boxes on screen count in. */
function zoomOf(element: HTMLElement): number {
  return element.offsetWidth === 0 ? 1 : element.getBoundingClientRect().width / element.offsetWidth || 1
}

/** A button that opens `list`, chips of a pod, each on a line with its words beside it (`podRow.css`). */
export function PodList({
  slot,
  owner,
  label,
  title,
  className,
  list,
  children,
}: {
  slot: string
  owner: string
  /** What the button is called aloud. */
  label: string
  title: string
  className: string
  list: ReactNode
  children: ReactNode
}) {
  return (
    <Popover>
      <PopoverTrigger
        data-slot={slot}
        aria-label={label}
        title={title}
        className={cn(
          'hit-area cursor-pointer outline-offset-2 outline-primary hover:brightness-125 focus-visible:outline-2',
          className,
        )}
      >
        {children}
      </PopoverTrigger>
      <PopoverContent
        align="end"
        data-slot="pod-all"
        className="w-auto max-w-[min(20rem,calc(100vw-1rem))] min-w-48 gap-1 p-3 text-sm"
      >
        <PopoverTitle>{owner}</PopoverTitle>
        {list}
      </PopoverContent>
    </Popover>
  )
}

/**
 * A row of chips as high as `className` says and as wide as its pod, whatever it holds. `coach` is the lesson's anchor
 * of the row. The list behind "+N" draws the same chips under each other, each with its words beside it (`podRow.css`).
 */
export function PodRow({
  slot,
  owner,
  className,
  coach,
  folds = false,
  children,
}: {
  slot: string
  /** Whose pod it is, the title of the list. */
  owner: string
  className?: string | undefined
  coach?: CoachMark | undefined
  /** The row takes no room while it holds nothing; else it keeps its height for what comes. */
  folds?: boolean
  children: ReactNode
}) {
  const row = useRef<HTMLDivElement>(null)
  const more = useRowFit(row)
  return (
    <div
      {...coach}
      data-slot={slot}
      data-pod-row=""
      className={cn(
        'relative min-w-0 shrink-0',
        folds && 'has-[>[data-slot=pod-chips]:empty]:hidden',
        className,
      )}
    >
      <div
        ref={row}
        data-slot="pod-chips"
        className="flex h-full min-w-0 items-center gap-1 whitespace-nowrap *:shrink-0"
      >
        {children}
      </div>
      {more === 0 ? null : (
        <PodList
          slot="pod-row-more"
          owner={owner}
          label={`${more} more about ${owner}, shows them all`}
          title={`${more} more: show them all`}
          // A finger presses a box of 44 px around the sign, moved as every press area of its row is (`--hit-shift`).
          className="absolute top-[calc(50%+var(--hit-shift,0px))] right-0 flex min-w-8 -translate-y-1/2 items-center rounded-lg pointer-coarse:h-11 pointer-coarse:min-w-11"
          list={children}
        >
          <span className="relative top-[calc(-1*var(--hit-shift,0px))] flex h-6 min-w-full items-center justify-center rounded-lg border border-border-strong bg-background text-xs font-semibold tabular-nums pointer-coarse:h-8">
            +{more}
          </span>
        </PodList>
      )}
    </div>
  )
}
