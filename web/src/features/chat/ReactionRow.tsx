import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { REACTION_SET } from './reactionSet'

/** One place of the row, 44 px under a finger. */
export const REACTION_CELL =
  'flex size-8 items-center justify-center rounded-md outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:size-11'

/** The set of reactions as buttons, with room for one more thing at the end of the row. */
export function ReactionRow({
  onPick,
  className,
  children,
}: {
  onPick(emoji: string): void
  className?: string
  children?: ReactNode
}) {
  return (
    <div
      className={cn(
        'grid gap-0.5',
        children === undefined
          ? 'grid-cols-8 pointer-coarse:grid-cols-4'
          : 'grid-cols-9 pointer-coarse:grid-cols-5',
        className,
      )}
    >
      {REACTION_SET.map(({ emoji, word }) => (
        <button
          key={emoji}
          type="button"
          title={word}
          aria-label={word}
          onClick={() => onPick(emoji)}
          className={cn(REACTION_CELL, 'text-xl pointer-coarse:text-2xl')}
        >
          {emoji}
        </button>
      ))}
      {children}
    </div>
  )
}
