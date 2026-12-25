import { useEffect, useRef } from 'react'
import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

/** One row of the list: its key, what is drawn, and the words a screen reader says. */
export interface Completion {
  key: string
  mark: ReactNode
  label: string
  /** What tells it apart from the others, behind it. */
  hint?: string | undefined
}

/** The id of row `at` of the list `id`, for `aria-activedescendant`. */
export const completionId = (id: string, at: number): string => `${id}-${at}`

/**
 * What the word being typed can become, over the lines above the box: rows under a mouse, one row of chips to push
 * sideways under a finger, where the keyboard leaves little of the talk in sight. The focus stays in the box.
 */
export function CompletionList({
  id,
  label,
  rows,
  active,
  onPick,
}: {
  id: string
  label: string
  rows: readonly Completion[]
  active: number
  onPick(at: number): void
}) {
  const list = useRef<HTMLUListElement>(null)
  useEffect(() => {
    // jsdom has no scrollIntoView.
    list.current?.children[active]?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
  }, [active])
  return (
    <ul
      ref={list}
      id={id}
      role="listbox"
      aria-label={label}
      data-slot="completions"
      // A press would take the focus from the box, and on a phone the keyboard with it.
      onPointerDown={(event) => event.preventDefault()}
      onMouseDown={(event) => event.preventDefault()}
      className="absolute inset-x-0 bottom-full z-20 mb-1 flex max-h-52 flex-col overflow-auto overscroll-contain rounded-md border bg-popover p-1 text-sm text-popover-foreground shadow-e2 pointer-coarse:flex-row pointer-coarse:gap-1"
    >
      {rows.map((row, at) => (
        <li
          key={row.key}
          id={completionId(id, at)}
          role="option"
          aria-selected={at === active}
          onClick={() => onPick(at)}
          className={cn(
            'flex h-8 shrink-0 cursor-pointer items-center gap-2 rounded-sm px-2 pointer-coarse:h-11 pointer-coarse:max-w-48',
            at === active ? 'bg-accent text-accent-foreground' : 'hover:bg-muted',
          )}
        >
          {row.mark}
          <span className="truncate">{row.label}</span>
          {row.hint === undefined ? null : (
            <span className="shrink-0 text-xs text-muted-foreground"> {row.hint}</span>
          )}
        </li>
      ))}
    </ul>
  )
}
