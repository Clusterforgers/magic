import { Crosshair, Minus } from 'lucide-react'
import { useRef } from 'react'
import type { Ref } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { HIGHLIGHT, NARROW_PX } from '../cardSize'
import { CardFace } from '../CardFace'
import { ChosenMark } from '../ChosenMark'
import { CardWidthContext } from '../ImageFace'
import { useBoxWidth } from '../useBoxHeight'
import { usePreviewHandlers } from '../usePreviewHandlers'
import { useChoiceAnchor } from './choiceAnchor'

/** How a card of a prompt is sized: whole (cost and type line) or compact (name, cost and power); under 76 px wide a card draws the compact face. */
export type PromptCardSize = 'normal' | 'compact'

/**
 * The box of each size, 5:7 like a card: a whole card up to 7 rem wide on a tall window, and no taller than the room of
 * its grid (`--choice-room`), so a row is always whole; in the band's row of cards the width it sets (`--choice-fit`,
 * `stripCardWidth`); whole class names, so Tailwind can see them.
 */
export const PROMPT_CARD_BOX: Record<PromptCardSize, string> = {
  normal:
    '[--card-h:calc(var(--card-w)*7/5)] [--card-w:var(--choice-fit,max(3rem,min(7rem,11dvh,calc((var(--choice-room,20rem)_-_2rem)*5/7))))] max-sm:[--card-w:4.75rem]',
  compact:
    '[--card-h:calc(var(--card-w)*7/5)] [--card-w:max(3rem,min(3.75rem,calc((var(--choice-room,20rem)_-_2rem)*5/7)))]',
}

/** Up to this many cards on offer are drawn whole; a longer list is compact, so a row holds more cards. */
export const NORMAL_UP_TO = 12

/**
 * The box of a card in the long-list overlay: 5:7 at the width the panel's layout picked (`--overlay-card-w`, set on the
 * grid by `CardChoices`), whole at any size the layout allows.
 */
const OVERLAY_CARD_BOX = '[--card-h:calc(var(--card-w)*7/5)] [--card-w:var(--overlay-card-w,5.5rem)]'

/** The size for a list of `count` cards. */
export function tileSizeFor(count: number): PromptCardSize {
  return count <= NORMAL_UP_TO ? 'normal' : 'compact'
}

/** Props of `PromptCard`. */
export interface PromptCardProps {
  id: ObjectId
  /** What a screen reader calls the card; two cards of one name are told apart by the caller. */
  label: string
  size: PromptCardSize
  /** The card is in the choice; undefined for a card a press moves, which is no toggle (`CardTrays`). */
  chosen: boolean | undefined
  /** The choice is full and this card is not in it. */
  closed: boolean
  /** The one card of its list that Tab reaches. */
  tabbable: boolean
  /** The key that toggles the card, if it has one. */
  hotkey?: string | undefined
  /** A click or activation on a card that is not closed. */
  onPress(id: ObjectId): void
  /** The card stands in the long-list overlay, at the width its grid sets (`OVERLAY_CARD_BOX`). */
  overlay?: boolean
  /** A short word on the card about this choice ("Targeted"), drawn on its top edge and read after its name. */
  badge?: string | undefined
  /** The number of a card whose name another offered card shares, drawn at the middle of its left edge and on its object of the table (`twins.ts`). */
  twin?: number | undefined
  /** How many equal cards the picture stands for (`equalCards.ts`); one when left out. */
  count?: number
  /** How many of them are in the choice. */
  taken?: number
  /** What tells the card from the others of its name ("tapped"), drawn across its middle; its label says it too. */
  apart?: string | undefined
  /** Takes one of several equal cards back out of the choice. */
  onLess?: (() => void) | undefined
  ref?: Ref<HTMLButtonElement>
}

/**
 * A card offered by a prompt, drawn from the view like a card of the table but as a toggle of its own: it carries
 * `data-candidate` (never `data-object-id`, which belongs to the table's card the same object is) and shows its
 * choice by a check and a ring, never by colour alone. A card the view does not hold is a face-down stand-in.
 */
export function PromptCard({
  id,
  label,
  size,
  chosen,
  closed,
  tabbable,
  hotkey,
  onPress,
  overlay = false,
  badge,
  twin,
  count = 1,
  taken = 0,
  apart,
  onLess,
  ref,
}: PromptCardProps) {
  const object = usePlay((state) => state.objectsById[id])
  // A box over the whole card, measured: the card's width is set by CSS (the room of its list).
  const box = useRef<HTMLSpanElement | null>(null)
  const width = useBoxWidth(box)
  // A full face narrower than this cuts its foot line: the compact face keeps the name, the cost and the stats whole.
  const face = size === 'compact' || (width !== null && width < NARROW_PX) ? 'compact' : 'normal'
  const handlers = usePreviewHandlers(
    id,
    () => {
      if (!closed) onPress(id)
    },
    useChoiceAnchor(),
  )
  const tile = (
    <button
      ref={ref}
      type="button"
      data-candidate={id}
      data-count={count > 1 ? count : undefined}
      data-chosen={chosen || undefined}
      data-size={size}
      data-face={face}
      aria-label={badge === undefined ? label : `${label}, ${badge.toLowerCase()}`}
      aria-pressed={chosen}
      aria-disabled={closed || undefined}
      aria-keyshortcuts={hotkey}
      tabIndex={tabbable ? 0 : -1}
      {...handlers}
      className={cn(
        'relative grid h-(--card-h) w-(--card-w) shrink-0 place-items-center rounded-md outline-offset-2 outline-primary focus-visible:outline-2',
        overlay ? OVERLAY_CARD_BOX : PROMPT_CARD_BOX[size],
        chosen
          ? HIGHLIGHT.selected
          : closed
            ? HIGHLIGHT.dimmed
            : 'ring-1 ring-border-strong hover:ring-2 hover:ring-primary',
      )}
    >
      {object === undefined ? (
        <span
          data-slot="card-face"
          data-hidden=""
          className="grid h-(--card-h) w-(--card-w) place-items-center rounded-md border-2 border-border-strong bg-muted text-xs text-muted-foreground"
        >
          Card
        </span>
      ) : (
        // Every card of a choice stands upright and whole, tapped or not, so the row reads as one size.
        <CardWidthContext.Provider value={width}>
          <CardFace object={object} role={null} size={face} cost={face === 'compact'} fit upright />
        </CardWidthContext.Provider>
      )}
      {badge === undefined ? null : (
        <span
          aria-hidden="true"
          data-slot="card-badge"
          className="absolute top-1 left-1/2 z-10 inline-flex max-w-[90%] -translate-x-1/2 items-center gap-1 truncate rounded-sm bg-warning px-1 text-xs leading-snug font-medium text-warning-foreground shadow-sm"
        >
          <Crosshair className="size-3 shrink-0" />
          {badge}
        </span>
      )}
      <span ref={box} aria-hidden="true" className="pointer-events-none absolute inset-0" />
      {twin === undefined ? null : (
        <span
          aria-hidden="true"
          data-slot="twin-number"
          className="absolute top-1/2 -left-2 z-20 inline-flex h-5 -translate-y-1/2 min-w-5 items-center justify-center rounded-full bg-primary px-1 text-xs font-bold text-primary-foreground tabular-nums ring-2 ring-background"
        >
          {twin}
        </span>
      )}
      {apart === undefined ? null : (
        <span
          aria-hidden="true"
          data-slot="card-apart"
          className="absolute inset-x-1.5 top-1/2 z-10 line-clamp-2 -translate-y-1/2 rounded-sm bg-background/90 px-1 text-center text-xs leading-snug font-medium text-foreground"
        >
          {apart}
        </span>
      )}
      {count < 2 ? null : (
        <span
          aria-hidden="true"
          data-slot="card-count"
          className="absolute top-[30%] -right-2 z-20 rounded-full bg-foreground px-1.5 text-xs leading-5 font-semibold whitespace-nowrap text-background tabular-nums ring-2 ring-background"
        >
          {taken === 0 ? `×${count}` : `${taken} of ${count}`}
        </span>
      )}
      {chosen ? <ChosenMark /> : null}
      {/* The minus stands where the key was. */}
      {hotkey === undefined || (onLess !== undefined && taken > 0) ? null : (
        <kbd
          aria-hidden="true"
          data-slot="key-hint"
          className="absolute bottom-1 left-1 inline-flex min-w-5 items-center justify-center rounded border border-border-strong bg-background px-1 font-mono text-xs text-foreground"
        >
          {hotkey}
        </kbd>
      )}
    </button>
  )
  if (onLess === undefined) return tile
  // Several equal cards: a press takes one more, and the button at the corner puts one back.
  return (
    <span data-slot="card-stack" className="relative inline-grid shrink-0">
      {tile}
      {taken === 0 ? null : (
        <button
          type="button"
          tabIndex={-1}
          data-slot="card-less"
          aria-label={`Put back one ${label}`}
          onClick={onLess}
          className="absolute -bottom-2 -left-2 z-30 grid size-7 place-items-center rounded-full bg-background text-foreground ring-2 ring-border-strong after:absolute after:-inset-2 hover:ring-primary pointer-fine:after:hidden"
        >
          <Minus aria-hidden="true" className="size-4" />
        </button>
      )}
    </span>
  )
}
