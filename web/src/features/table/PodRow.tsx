/** One row of a pod, or a block of a few lines: the chips that fit stand whole, a "+N" at its end counts the rest and opens the list of them all in words. */
import { useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode, RefObject } from 'react'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import type { CoachMark } from '@/features/learn/anchors'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { DeckListDialog } from './DeckListDialog'
import './podRow.css'
import { fitRow, sameFit } from './rowFit'
import type { RowFit } from './rowFit'

/** The width kept for "+N" in px: `min-w-8`, a finger's 44 under a coarse pointer. */
const MORE_PX = 32
const MORE_COARSE_PX = 44
/** The width kept for "+N more" in px, and for each further digit of N. */
const MORE_WORD_PX = 62
const DIGIT_PX = 8
/** The gap between chips in px (`gap-1`). */
const GAP_PX = 4

/** The chips of a row: its children, those of a group that has no box of its own (`contents`) in its place. */
function chipsOf(row: Element): HTMLElement[] {
  return [...row.children].flatMap((child) =>
    !(child instanceof HTMLElement) ? [] : child.classList.contains('contents') ? chipsOf(child) : [child],
  )
}

/** How many chips a row counts at its end, and whether the word "more" stands there. */
export interface RowMore {
  count: number
  worded: boolean
}

const NOTHING_MORE: RowMore = { count: 0, worded: false }

/**
 * Hides the chips of `row` that its width does not hold whole (`data-past`) and counts them; before that a chip with a
 * shorter form (`data-terse`) takes it (`data-short`, `podRow.css`). It measures again whenever
 * the row or any chip in it changes its size and whenever chips come, go or change their words, before the next paint.
 * `sign` is the width in px of a count that is no button; without it `worded` says that "+N more" fits as well as "+N".
 */
export function useRowFit(row: RefObject<HTMLElement | null>, lines = 1, sign?: number): RowMore {
  const [more, setMore] = useState<RowMore>(NOTHING_MORE)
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
      const over = !fitRow(
        widths.map((width) => ({ width, give: 0, empty: false })),
        room,
        GAP_PX,
        0,
        lines,
      ).kept.every(Boolean)
      const terse = over ? drawn.filter((chip) => chip.dataset['terse'] !== undefined) : []
      for (const chip of terse) chip.dataset['short'] = ''
      const shorts = new Map(terse.map((chip) => [chip, widthOf(chip)]))
      for (const chip of terse) delete chip.dataset['short']
      const coarse = over && window.matchMedia('(pointer: coarse)').matches
      const items = drawn.map((chip, at) => {
        const short = shorts.get(chip)
        return {
          width: widths[at] ?? 0,
          ...(short === undefined ? {} : { short }),
          give: Number(chip.dataset['give'] ?? 0),
          empty: chip.dataset['none'] !== undefined,
        }
      })
      const fitting = (reserve: number): RowFit => fitRow(items, room, GAP_PX, reserve, lines)
      const found = fitting(sign ?? (coarse ? MORE_COARSE_PX : MORE_PX))
      const worded =
        sign === undefined &&
        found.more > 0 &&
        sameFit(found, fitting(MORE_WORD_PX + DIGIT_PX * (String(found.more).length - 1)))
      delete element.dataset['measuring']
      if (found.more > 0) element.dataset['more'] = worded ? 'word' : ''
      else delete element.dataset['more']
      drawn.forEach((chip, at) => {
        if (found.kept[at] !== true) chip.dataset['past'] = ''
        if (found.short[at] === true) chip.dataset['short'] = ''
      })
      setMore((now) =>
        now.count === found.more && now.worded === worded ? now : { count: found.more, worded },
      )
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
  }, [row, lines, sign])
  return more
}

/** How many times its own px a pod is drawn on a large screen (`pod-zoom`), which its boxes on screen count in. */
function zoomOf(element: HTMLElement): number {
  return element.offsetWidth === 0 ? 1 : element.getBoundingClientRect().width / element.offsetWidth || 1
}

/**
 * A button that opens `list`, chips of a pod, each on a line with its words beside it (`podRow.css`); with `deck` in the
 * window of that seat's deck list, above the cards, so one press shows both.
 */
export function PodList({
  slot,
  owner,
  label,
  title,
  className,
  list,
  deck,
  children,
}: {
  slot: string
  owner: string
  /** What the button is called aloud. */
  label: string
  title: string
  className: string
  list: ReactNode
  deck?: PlayerId | undefined
  children: ReactNode
}) {
  const [open, setOpen] = useState(false)
  const look = cn(
    'relative hit-area cursor-pointer outline-offset-2 outline-primary hover:brightness-125 focus-visible:outline-2',
    className,
  )
  if (deck !== undefined)
    return (
      <>
        <button
          type="button"
          data-slot={slot}
          aria-haspopup="dialog"
          aria-label={label}
          title={title}
          className={look}
          onClick={() => setOpen(true)}
        >
          {children}
        </button>
        <DeckListDialog seat={deck} open={open} onOpenChange={setOpen} head={list} />
      </>
    )
  return (
    <Popover>
      <PopoverTrigger data-slot={slot} aria-label={label} title={title} className={look}>
        {children}
      </PopoverTrigger>
      <PopoverContent
        align="end"
        data-slot="pod-all"
        className="relative max-h-[min(var(--available-height),calc(100dvh-2rem))] w-auto max-w-[min(20rem,calc(100vw-1rem))] min-w-48 gap-1 overflow-y-auto p-3 text-sm"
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
  lines = 1,
  children,
}: {
  slot: string
  /** Whose pod it is, the title of the list. */
  owner: string
  className?: string | undefined
  coach?: CoachMark | undefined
  /** The row takes no room while it holds nothing; else it keeps its height for what comes. */
  folds?: boolean
  /** The most lines the chips wrap to; the block is as high as those it needs. */
  lines?: number
  children: ReactNode
}) {
  const row = useRef<HTMLDivElement>(null)
  const { count: more, worded } = useRowFit(row, lines)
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
        data-lines={lines > 1 ? lines : undefined}
        className={cn(
          'flex min-w-0 items-center gap-1 whitespace-nowrap *:shrink-0',
          // While the seat can be picked, a press on its chips picks it, as one on the lines of its piles does.
          'in-data-defender:pointer-events-none',
          lines > 1 ? 'flex-wrap' : 'h-full',
        )}
      >
        {children}
      </div>
      {more === 0 ? null : (
        <PodList
          slot="pod-row-more"
          owner={owner}
          label={`+${more} more about ${owner}, shows them all`}
          title={`${more} more: show them all`}
          // A finger presses a box of 44 px around the sign, moved as every press area of its row is (`--hit-shift`).
          className={cn(
            // The box itself is moved, so its press area moves no further.
            'absolute right-0 flex min-w-8 -translate-y-1/2 items-center rounded-lg pointer-coarse:min-w-11 after:[--hit-shift:0px]',
            // Only the row of a two-line pod has the room for it: elsewhere the box is the sign's and the area reaches past it.
            slot === 'pod-figures' ? 'pointer-coarse:h-11' : 'pointer-coarse:h-8',
            lines > 1
              ? 'top-[calc(100%-0.75rem+var(--hit-shift,0px))] pointer-coarse:top-[calc(100%-1rem+var(--hit-shift,0px))]'
              : 'top-[calc(50%+var(--hit-shift,0px))]',
          )}
          list={children}
        >
          <span
            className={cn(
              'relative top-[calc(-1*var(--hit-shift,0px))] flex h-6 min-w-full items-center justify-center rounded-lg border border-border-strong bg-background text-xs font-semibold tabular-nums pointer-coarse:h-8',
              worded && 'px-1.5',
            )}
          >
            +{more} {worded ? <span className="ml-1 font-medium">more</span> : null}
          </span>
        </PodList>
      )}
    </div>
  )
}
