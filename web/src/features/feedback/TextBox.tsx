import { useId } from 'react'
import type { Ref } from 'react'
import { cn } from '@/lib/utils'
import { charsOf, cutTo } from './words'

/** One short box under its question, with how many characters are left once few are. */
export function TextBox({
  label,
  optional = false,
  value,
  most,
  ref,
  onChange,
  onSend,
}: {
  label: string
  optional?: boolean
  value: string
  most: number
  ref?: Ref<HTMLTextAreaElement>
  onChange: (value: string) => void
  /** Ctrl or Cmd with Enter. */
  onSend: () => void
}) {
  const field = useId()
  const left = most - charsOf(value)
  return (
    <div className="grid gap-1">
      <div className="flex items-baseline justify-between gap-2">
        <label htmlFor={field} className="text-sm font-medium">
          {label}
          {optional ? <span className="font-normal text-muted-foreground"> (optional)</span> : null}
        </label>
        <span aria-live="polite" className="shrink-0 text-xs text-muted-foreground tabular-nums">
          {left <= 40 ? `${left} left` : ''}
        </span>
      </div>
      <textarea
        id={field}
        ref={ref}
        value={value}
        rows={optional ? 1 : 2}
        dir="auto"
        // 16 px on touch: a phone zooms the page into a smaller field.
        className={cn(
          'w-full resize-none rounded-lg border border-input bg-background px-3 py-1.5 text-sm text-foreground pointer-coarse:text-base',
          // One row until more is written, so the window leaves a question under it free.
          optional ? 'field-sizing-content max-h-22 min-h-9 pointer-coarse:min-h-11' : 'h-16',
        )}
        onChange={(event) => onChange(cutTo(event.target.value, most))}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || !(event.ctrlKey || event.metaKey) || event.nativeEvent.isComposing)
            return
          event.preventDefault()
          onSend()
        }}
      />
    </div>
  )
}
