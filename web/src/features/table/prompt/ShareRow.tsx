import type { ChangeEvent, FocusEvent, KeyboardEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type { Target } from '@/protocol/generated'
import { cn } from '@/lib/utils'
import { TargetFace } from './TargetFace'
import { targetKey } from './targetText'

/** Props of one row of a division. */
export interface ShareRowProps {
  target: Target
  label: string
  /** The label its controls speak, where two rows are of one card. */
  spoken?: string | undefined
  share: number
  /** The least this row may hold: one, or zero where that takes the target back. */
  min?: number
  /** The most this row may hold given what the others hold. */
  max: number
  active?: boolean
  /** Whether the row draws the card; without it the row is one line high where the name fits beside its stepper. */
  face?: boolean
  /** What the share comes to ("dies"), beside the name. */
  note?: string | undefined
  /** Gives this row everything; left out where a row may not take it all. */
  onAll?: (() => void) | undefined
  /** What the button for the most says: "All", or "Max" where a row may hold more than is asked for. */
  mostLabel?: 'All' | 'Max'
  inputRef?(element: HTMLInputElement | null): void
  onEnter?(): void
  onLeave?(): void
  onChange(wanted: number): void
}

/** One target: its picture (a card) or its seat, its name, and a stepper (less, a number, more) for its share. */
export function ShareRow({
  target,
  label,
  spoken = label,
  share,
  min = 1,
  max,
  active = false,
  face = true,
  note,
  onAll,
  mostLabel = 'All',
  inputRef,
  onEnter,
  onLeave,
  onChange,
}: ShareRowProps) {
  const step = (by: number) => () => onChange(share + by)
  const key = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (!face && (event.key === 'Home' || event.key === 'End')) {
      event.preventDefault()
      onChange(event.key === 'Home' ? min : max)
      return
    }
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
    event.preventDefault()
    onChange(share + (event.key === 'ArrowUp' ? 1 : -1))
  }
  // A long list of rows without pictures is walked a row at a time: the arrows, Home and End do what the buttons do.
  const tab = face ? undefined : -1
  return (
    <li
      data-slot="divide-row"
      data-target={targetKey(target)}
      data-active={active}
      onFocus={() => onEnter?.()}
      onBlur={(event: FocusEvent<HTMLLIElement>) => {
        if (!event.currentTarget.contains(event.relatedTarget)) onLeave?.()
      }}
      className={cn(
        'flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border bg-background px-2 py-1.5 data-[active=true]:border-ring data-[active=true]:ring-2 data-[active=true]:ring-ring/50',
        !face && 'py-2',
        // A low screen holds a row in one line: the name is cut, and the card is seen where it is pressed.
        'low:flex-nowrap low:gap-x-2 low:py-1',
      )}
    >
      {face && 'Object' in target ? (
        <span className="contents low:hidden">
          <TargetFace id={target.Object.id} />
        </span>
      ) : null}
      <span
        className={cn(
          'min-w-0 flex-1 text-sm font-medium break-words low:basis-0 low:truncate',
          face ? 'basis-20' : 'basis-28',
        )}
      >
        {note === undefined ? null : (
          <span className="hidden text-muted-foreground low:inline">{note} · </span>
        )}
        {label}
        {note === undefined ? null : <span className="text-muted-foreground low:hidden"> · {note}</span>}
      </span>
      <div
        role="group"
        aria-label={`Share for ${spoken}`}
        className="flex shrink-0 items-center gap-1.5 low:gap-1"
      >
        <Button
          type="button"
          tabIndex={tab}
          variant="outline"
          className="h-10 w-10 px-0 aria-disabled:opacity-50"
          aria-label={`Less for ${spoken}`}
          aria-disabled={share <= min}
          onClick={step(-1)}
        >
          <span aria-hidden="true">−</span>
        </Button>
        <Input
          ref={inputRef}
          type="number"
          inputMode="numeric"
          min={min}
          max={max}
          step={1}
          value={share}
          aria-label={`Amount for ${spoken}`}
          className={cn(
            'h-10 text-center [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none',
            face ? 'w-16 low:w-12 low:px-1' : 'w-12 px-1',
          )}
          onFocus={(event: FocusEvent<HTMLInputElement>) => {
            event.currentTarget.select()
          }}
          onChange={(event: ChangeEvent<HTMLInputElement>) => onChange(Number(event.target.value))}
          onKeyDown={key}
        />
        <Button
          type="button"
          tabIndex={tab}
          variant="outline"
          className="h-10 w-10 px-0 aria-disabled:opacity-50"
          aria-label={`More for ${spoken}`}
          aria-disabled={share >= max}
          onClick={step(1)}
        >
          <span aria-hidden="true">+</span>
        </Button>
        {onAll === undefined ? null : (
          <Button
            type="button"
            tabIndex={tab}
            variant="outline"
            className="h-10 px-2.5 aria-disabled:opacity-50"
            aria-label={`${mostLabel === 'All' ? 'All at' : 'Max for'} ${spoken}`}
            aria-disabled={share >= max}
            onClick={onAll}
          >
            {mostLabel}
          </Button>
        )}
      </div>
    </li>
  )
}
