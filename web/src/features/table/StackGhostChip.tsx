import { cn } from '@/lib/utils'
import { FxMark } from './fx/FxMark'
import { useCardFx } from './fx/hooks'
import { isMarkFx } from './fx/model'
import type { Ghost } from './fx/model'

/**
 * The chip of an ability that has just left the stack, while its end mark plays and it fades. It draws `over` the chip
 * that followed it, taking no room in the row, so that chip keeps its place and stays on show (`placeGhosts`); a ghost
 * that stood last stands in the row where it was. It is `aria-hidden`, takes no pointer and has no `data-object-id`:
 * the game has already moved on.
 */
export function StackGhostChip({ ghost, over = false }: { ghost: Ghost; over?: boolean }) {
  const fx = useCardFx(ghost.object.id)
  const face = (
    <span
      className={cn(
        'relative flex h-7 items-center gap-1.5 rounded-md border bg-background px-2 text-sm font-medium max-sm:h-6',
        // Over a chip it covers that chip's box and no more, its name giving way to its mark (`fx.css`).
        over ? '@container w-full' : 'max-w-48',
      )}
    >
      <span className="truncate">{ghost.object.name}</span>
      {fx.map((entry) =>
        isMarkFx(entry.kind) ? <FxMark key={entry.token} kind={entry.kind} inline /> : null,
      )}
    </span>
  )
  return over ? (
    <span
      aria-hidden="true"
      data-stack-ghost={ghost.object.id}
      data-over=""
      className="fx-ghost-chip pointer-events-none absolute inset-0 z-10 flex items-center"
    >
      {face}
    </span>
  ) : (
    <li
      aria-hidden="true"
      data-stack-ghost={ghost.object.id}
      className="fx-ghost-chip pointer-events-none shrink-0"
    >
      {face}
    </li>
  )
}
