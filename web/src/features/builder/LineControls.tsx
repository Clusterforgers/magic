import { EllipsisVerticalIcon, HandIcon, MinusIcon, PlusIcon } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { BY_HAND_TITLE } from '@/lib/byHand'
import { cn } from '@/lib/utils'
import type { CardHit, DeckZone } from '@/protocol/generated'
import { MAX_DECK_CARDS } from './deckEdit'
import type { Line } from './deckEdit'
import { ZONE_THE, ZONE_TO, zonesFor } from './zones'

/** What a line can do; each takes the line's zone and card, so the pane passes one set for all lines. */
export interface LineActions {
  increment: (zone: DeckZone, oracleId: string) => void
  decrement: (zone: DeckZone, oracleId: string) => void
  remove: (zone: DeckZone, oracleId: string) => void
  /** Sets the copies of a line; the deck's limit cuts it back. */
  setCount: (zone: DeckZone, oracleId: string, count: number) => void
  move: (zone: DeckZone, oracleId: string, to: DeckZone, count?: number) => void
  /** Marks a card "play by hand" (`on`) in every zone, or gives it back to the rules. */
  byHand: (oracleId: string, on: boolean) => void
  /** Opens the preview of a card; `opener` is the control focus returns to. */
  preview: (card: CardHit, opener: HTMLElement) => void
  /** The art of the lines: absent where the art cannot be chosen. */
  art?: ArtActions
}

/** The art a line shows and how to choose another. */
export interface ArtActions {
  /** The printing a line is drawn in: its own, else the account's preferred one; null for the default. */
  of: (line: Line) => string | null
  /** Opens the art picker of a line; `opener` is the control focus returns to. */
  choose: (line: Line, opener: HTMLElement) => void
}

/**
 * Takes a copy out by `remove` and keeps the keyboard in the list: the last copy takes its line and its buttons away, so
 * the focus goes on to the same button of the next line, else of the one before.
 */
function removeOne(button: HTMLElement, remove: () => void): void {
  const all = Array.from(document.querySelectorAll<HTMLElement>('button[data-remove-one]'))
  const at = all.indexOf(button)
  const beside = [...all.slice(at + 1), ...all.slice(0, at).toReversed()]
  remove()
  requestAnimationFrame(() => {
    if (button.isConnected || document.activeElement !== document.body) return
    beside.find((other) => other.isConnected)?.focus({ preventScroll: true })
  })
}

/**
 * The number of copies as a field: a number typed there stands on Enter or once the field is left, so thirty basic lands
 * are not thirty presses. An empty field, or anything but a number, leaves the line as it was.
 */
function CountField({ line, actions }: { line: Line; actions: LineActions }) {
  const { zone, card, count } = line
  const [typed, setTyped] = useState<string | null>(null)
  const take = (): void => {
    setTyped(null)
    if (typed === null || !/^\d+$/.test(typed) || Number(typed) === count) return
    actions.setCount(zone, card.oracle_id, Number(typed))
  }
  return (
    <Input
      data-count
      aria-label={`Copies of ${card.name}`}
      inputMode="numeric"
      autoComplete="off"
      maxLength={String(MAX_DECK_CARDS).length}
      value={typed ?? count}
      className="h-7 w-10 px-1 text-center text-sm font-medium tabular-nums pointer-coarse:text-base"
      onFocus={(event) => event.target.select()}
      onChange={(event) => setTyped(event.target.value.trim())}
      onBlur={take}
      onKeyDown={(event) => {
        if (event.key === 'Enter') take()
        else if (event.key === 'Escape' && typed !== null) {
          event.stopPropagation()
          setTyped(null)
        }
      }}
    />
  )
}

/** The copies of a line with minus, the number as a field, and plus; the last copy removed takes the line out. */
export function Copies({
  line,
  room,
  actions,
  className,
}: {
  line: Line
  /** False when the deck is at its card limit, so another copy cannot be added. */
  room: boolean
  actions: LineActions
  className?: string
}) {
  const { zone, card, count } = line
  const id = card.oracle_id
  return (
    <div
      role="group"
      aria-label={`${card.name}: ${count} in ${ZONE_THE[zone]}`}
      className={cn('flex items-center', className)}
    >
      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        aria-label={`Remove one ${card.name}`}
        data-remove-one=""
        onClick={(event) => removeOne(event.currentTarget, () => actions.decrement(zone, id))}
      >
        <MinusIcon aria-hidden="true" />
      </Button>
      <CountField line={line} actions={actions} />
      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        aria-label={`Add one ${card.name}`}
        aria-disabled={!room || undefined}
        onClick={() => room && actions.increment(zone, id)}
      >
        <PlusIcon aria-hidden="true" />
      </Button>
    </div>
  )
}

/**
 * The toggle that has the table play a card by hand whatever its rules, for a card that misbehaves: pressed, the
 * game hosts every copy of it as a manual card and the check counts it as played by hand.
 */
export function ByHandToggle({ line, actions }: { line: Line; actions: LineActions }) {
  const { card } = line
  const on = line.byHand === true
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-sm"
      aria-pressed={on}
      aria-label={`Play ${card.name} by hand`}
      title={on ? `${BY_HAND_TITLE} by your choice` : 'Play by hand'}
      data-slot="line-by-hand"
      className={cn(on && 'bg-support-manual/12 text-support-manual hover:text-support-manual')}
      onClick={() => actions.byHand(card.oracle_id, !on)}
    >
      <HandIcon aria-hidden="true" />
    </Button>
  )
}

/** The menu that moves copies of a line to another zone; `withRemove` adds Remove for a layout without its own button. */
export function MoveMenu({
  line,
  format,
  actions,
  withRemove = false,
}: {
  line: Line
  format: string
  actions: LineActions
  withRemove?: boolean
}) {
  const { zone, card, count } = line
  const id = card.oracle_id
  const targets = zonesFor(format, card.type_line).filter((to) => to !== zone)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Move ${card.name} to another part of the deck`}
          />
        }
      >
        <EllipsisVerticalIcon aria-hidden="true" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Move to</DropdownMenuLabel>
          {targets.map((to) => (
            <DropdownMenuItem key={to} onClick={() => actions.move(zone, id, to)}>
              {count > 1 ? `All ${count} to ${ZONE_TO[to]}` : `To ${ZONE_TO[to]}`}
            </DropdownMenuItem>
          ))}
          {count > 1
            ? targets.map((to) => (
                <DropdownMenuItem key={`one-${to}`} onClick={() => actions.move(zone, id, to, 1)}>
                  {`One to ${ZONE_TO[to]}`}
                </DropdownMenuItem>
              ))
            : null}
        </DropdownMenuGroup>
        {withRemove ? (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuItem className="text-destructive" onClick={() => actions.remove(zone, id)}>
              {`Remove from ${ZONE_THE[zone]}`}
            </DropdownMenuItem>
          </>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
