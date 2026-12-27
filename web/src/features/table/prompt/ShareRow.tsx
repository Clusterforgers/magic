import type { ChangeEvent, FocusEvent, KeyboardEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type { Target } from '@/protocol/generated'
import { TargetFace } from './TargetFace'
import { targetKey } from './targetText'

/** Props of one row of a division. */
export interface ShareRowProps {
  target: Target
  label: string
  share: number
  /** The least this row may hold: one, or zero where that takes the target back. */
  min?: number
  /** The most this row may hold given what the others hold. */
  max: number
  active?: boolean
  /** What the share comes to ("dies"), beside the name. */
  note?: string | undefined
  /** Gives this row everything; left out where a row may not take it all. */
  onAll?: (() => void) | undefined
  inputRef?(element: HTMLInputElement | null): void
  onEnter?(): void
  onLeave?(): void
  onChange(wanted: number): void
}

/** One target: its picture (a card) or its seat, its name, and a stepper (less, a number, more) for its share. */
export function ShareRow({
  target,
  label,
  share,
  min = 1,
  max,
  active = false,
  note,
  onAll,
  inputRef,
  onEnter,
  onLeave,
  onChange,
}: ShareRowProps) {
  const step = (by: number) => () => onChange(share + by)
  const key = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
    event.preventDefault()
    onChange(share + (event.key === 'ArrowUp' ? 1 : -1))
  }
  return (
    <li
      data-slot="divide-row"
      data-target={targetKey(target)}
      data-active={active}
      onFocus={() => onEnter?.()}
      onBlur={(event: FocusEvent<HTMLLIElement>) => {
        if (!event.currentTarget.contains(event.relatedTarget)) onLeave?.()
      }}
      className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border bg-background px-2 py-1.5 data-[active=true]:border-ring data-[active=true]:ring-2 data-[active=true]:ring-ring/50"
    >
      {'Object' in target ? <TargetFace id={target.Object.id} /> : null}
      <span className="min-w-0 flex-1 text-sm font-medium break-words">
        {label}
        {note === undefined ? null : <span className="text-muted-foreground"> · {note}</span>}
      </span>
      <div role="group" aria-label={`Share for ${label}`} className="flex items-center gap-1.5">
        <Button
          type="button"
          variant="outline"
          className="h-10 w-10 px-0 aria-disabled:opacity-50"
          aria-label={`Less for ${label}`}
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
          aria-label={`Amount for ${label}`}
          className="h-10 w-16 text-center [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
          onFocus={(event: FocusEvent<HTMLInputElement>) => {
            event.currentTarget.select()
          }}
          onChange={(event: ChangeEvent<HTMLInputElement>) => onChange(Number(event.target.value))}
          onKeyDown={key}
        />
        <Button
          type="button"
          variant="outline"
          className="h-10 w-10 px-0 aria-disabled:opacity-50"
          aria-label={`More for ${label}`}
          aria-disabled={share >= max}
          onClick={step(1)}
        >
          <span aria-hidden="true">+</span>
        </Button>
        {onAll === undefined ? null : (
          <Button
            type="button"
            variant="outline"
            className="h-10 px-2.5 aria-disabled:opacity-50"
            aria-label={`All at ${label}`}
            aria-disabled={share >= max}
            onClick={onAll}
          >
            All
          </Button>
        )}
      </div>
    </li>
  )
}
