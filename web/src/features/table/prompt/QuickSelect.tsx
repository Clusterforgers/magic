import { useLayoutEffect, useRef } from 'react'
import { Button } from '@/components/ui/button'
import type { QuickRow } from './quickSelect'

/** Props of {@link QuickSelect}. */
export interface QuickSelectProps<T> {
  row: QuickRow<T>
  onSet(next: readonly T[]): void
}

/**
 * The row of quick selection buttons over a prompt's choices ([`quickButtons`](./quickSelect.ts)): only the ones that can
 * be pressed. The row keeps its height while the choice changes, so the cards under it stay where they are; each button
 * is 44 px high under a coarse pointer.
 */
export function QuickSelect<T>({ row, onSet }: QuickSelectProps<T>) {
  const box = useRef<HTMLDivElement>(null)
  // A button that did all it can leaves the row: the focus goes on to the first that is left.
  const pressed = useRef(false)
  useLayoutEffect(() => {
    if (!pressed.current) return
    pressed.current = false
    if (box.current?.contains(document.activeElement) === false) box.current.querySelector('button')?.focus()
  })
  if (!row.stands) return null
  return (
    <div
      ref={box}
      role="group"
      aria-label="Quick selection"
      data-slot="quick-select"
      className="flex min-h-8 flex-wrap gap-1.5 pointer-coarse:min-h-11"
    >
      {row.buttons.map((button) => (
        <Button
          key={button.kind}
          size="sm"
          variant="outline"
          data-kind={button.kind}
          onClick={() => {
            pressed.current = true
            onSet(button.next)
          }}
        >
          {button.label}
        </Button>
      ))}
    </div>
  )
}
