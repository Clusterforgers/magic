import type { ManaCost, Why } from '@/protocol/generated'
import { SymbolText } from '../SymbolText'
import { barredWords } from './barredText'

/**
 * An option that is there and cannot be chosen now, at its usual place among the others: greyed with a dashed edge as a
 * barred mode is, why under it in a few words. It takes no press, key or focus; the list names it as its description
 * (`id`), so a screen reader says it with the options.
 */
export function BarredLine({
  id,
  label,
  why,
  short,
}: {
  id: string
  label: string
  why: Why
  short?: ManaCost | undefined
}) {
  return (
    <p
      id={id}
      data-slot="barred-line"
      className="flex min-h-9 min-w-0 cursor-not-allowed flex-col justify-center rounded-lg border border-dashed border-border px-3 py-0.5 text-left text-sm leading-snug text-muted-foreground pointer-coarse:min-h-11"
    >
      <span className="min-w-0 break-words">
        <SymbolText text={label} />
        <span className="sr-only">, not now: </span>
      </span>
      <span data-slot="barred-why" className="text-xs font-medium break-words">
        <SymbolText text={barredWords(why, short)} />
      </span>
    </p>
  )
}
