/** The trays of a choice that parts or orders cards (scry, surveil, an order, two piles): a named tray and a card that is pressed to move. */
import { ChevronLeft, ChevronRight } from 'lucide-react'
import type { DragEventHandler, HTMLAttributes, ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { FOCUS_RING } from '../cardSize'
import { usePreviewHandlers } from '../usePreviewHandlers'
import { CornerKey } from './KeyHint'
import { PROMPT_CARD_BOX } from './PromptCard'
import type { PromptCardSize } from './PromptCard'
import { PromptPicture } from './PromptPicture'

/** Up to this many cards are drawn with their cost and type line; more use the compact face. */
const NORMAL_UP_TO = 3

/** The size of the cards of trays that hold `count` cards together. */
export const traySize = (count: number): PromptCardSize => (count <= NORMAL_UP_TO ? 'normal' : 'compact')

/** The grid the trays stand in: two side by side, in the panel's column too, where one under the other needs a scroll at 720 px. */
export const TRAYS =
  'grid basis-full grid-cols-[repeat(auto-fit,minmax(min(100%,6.5rem),1fr))] gap-2 overflow-y-auto'

/**
 * One tray: its name, how its cards are used, and its cards. An empty tray holds the place of a card, so it is as high as
 * with one card in it; the line about the press stands only where there is a card to press.
 */
export function Tray({
  name,
  count,
  slot,
  size,
  hint,
  children,
  ...rest
}: {
  /** What its cards are, or where they go: "Keep on top". */
  name: string
  count: number
  slot: string
  size: PromptCardSize
  /** What a press on its cards does: "Press a card to move it". */
  hint?: string | undefined
  children: ReactNode
  onDragOver?: DragEventHandler<HTMLElement>
  onDrop?: DragEventHandler<HTMLElement>
}) {
  return (
    <div
      role="group"
      aria-label={`${name}: ${count}`}
      data-slot={slot}
      data-tray=""
      className="flex min-w-0 flex-col gap-1.5 rounded-md border border-border bg-muted/40 p-1.5"
      {...rest}
    >
      <p aria-hidden="true" className="text-sm leading-tight font-semibold">
        {name}
      </p>
      {hint === undefined ? null : (
        <p className={cn('text-xs leading-tight text-muted-foreground', count === 0 && 'invisible')}>
          {hint}
        </p>
      )}
      {count === 0 ? (
        <p
          data-slot="pile-empty"
          className={cn(
            'mt-5 grid h-(--card-h) w-(--card-w) place-items-center rounded-md border border-dashed border-border-strong p-1 text-center text-xs leading-tight text-muted-foreground',
            PROMPT_CARD_BOX[size],
          )}
        >
          No cards
        </p>
      ) : (
        children
      )}
    </div>
  )
}

/** Props of `TrayCard`. */
export interface TrayCardProps extends Omit<HTMLAttributes<HTMLLIElement>, 'id'> {
  id: ObjectId
  object: ObjectView | undefined
  /** What the card is called among the cards on offer. */
  label: string
  size: PromptCardSize
  /** Its place in the tray, from 0, and how many cards lie there. */
  place: number
  count: number
  /** The words over the card: "Drawn next". */
  caption: string
  /** What a press does: "Send Island to the bottom". */
  act: string
  /** The name of that press for the focus it keeps. */
  move: 'cross' | 'first'
  /** Whether a press changes nothing now. */
  still?: boolean
  hotkey?: string | undefined
  onPress(id: ObjectId): void
  /** Moves the card one place toward the top (-1) or the bottom (1) of its tray. */
  onShift(id: ObjectId, by: -1 | 1): void
}

/**
 * A card of a tray: its place in words, its picture, and with other cards in the tray the two buttons that move it by one
 * place. A press on the picture acts; hover, focus and a hold read the card.
 */
export function TrayCard({
  id,
  object,
  label,
  size,
  place,
  count,
  caption,
  act,
  move,
  still = false,
  hotkey,
  onPress,
  onShift,
  className,
  ...rest
}: TrayCardProps) {
  const { onFocus, onBlur, ...press } = usePreviewHandlers(id, () => {
    if (!still) onPress(id)
  })
  const step = (by: -1 | 1) => (
    <Button
      size="icon-xs"
      variant="outline"
      className="pointer-coarse:h-11 pointer-coarse:min-w-0 pointer-coarse:flex-1"
      data-card={id}
      data-move={by === -1 ? 'up' : 'down'}
      aria-label={`Move ${label} ${by === -1 ? 'up' : 'down'}`}
      title={by === -1 ? 'Toward the top' : 'Toward the bottom'}
      disabled={by === -1 ? place === 0 : place === count - 1}
      focusableWhenDisabled
      onClick={() => onShift(id, by)}
    >
      {by === -1 ? <ChevronLeft aria-hidden="true" /> : <ChevronRight aria-hidden="true" />}
    </Button>
  )
  return (
    <li
      data-card={id}
      onFocus={onFocus}
      onBlur={onBlur}
      className={cn('flex min-w-0 flex-col items-center gap-1', className)}
      {...rest}
    >
      <span className="h-4 text-xs whitespace-nowrap text-muted-foreground tabular-nums">
        {caption}
        <span className="sr-only"> {label}</span>
      </span>
      <button
        type="button"
        data-card={id}
        data-move={move}
        aria-label={act}
        aria-keyshortcuts={hotkey}
        aria-disabled={still || undefined}
        className={cn(
          'relative rounded-md outline-offset-3',
          FOCUS_RING,
          still
            ? 'cursor-default'
            : 'cursor-pointer ring-1 ring-border-strong hover:ring-2 hover:ring-primary',
        )}
        {...press}
      >
        <PromptPicture object={object} size={size} />
        {hotkey === undefined ? null : <CornerKey>{hotkey}</CornerKey>}
      </button>
      {count < 2 ? null : (
        <span className="flex shrink-0 gap-1 pointer-coarse:w-full">
          {step(-1)}
          {step(1)}
        </span>
      )}
    </li>
  )
}
