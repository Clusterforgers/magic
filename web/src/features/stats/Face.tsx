import type { CSSProperties } from 'react'
import { cn } from '@/lib/utils'

/** A hue for a name, the same on every page. */
export function hueOf(id: string): number {
  let hash = 0
  for (const letter of id) hash = (hash * 31 + (letter.codePointAt(0) ?? 0)) % 360
  return hash
}

/** A player's initial on a ground of their own colour; decoration beside the name. */
export function Face({ id, name, className }: { id: string; name: string; className?: string }) {
  return (
    <span
      aria-hidden="true"
      style={{ '--seat-hue': hueOf(id) } as CSSProperties}
      className={cn(
        'seat-ground seat-mark grid size-10 shrink-0 place-items-center rounded-full border border-brass/60 font-display text-lg font-bold uppercase',
        className,
      )}
    >
      {name.slice(0, 1)}
    </span>
  )
}
