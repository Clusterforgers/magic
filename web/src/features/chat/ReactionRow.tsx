import { cn } from '@/lib/utils'
import { REACTION_SET } from './reactionSet'

/** The set of reactions as buttons, 44 px each under a finger. */
export function ReactionRow({ onPick, className }: { onPick(emoji: string): void; className?: string }) {
  return (
    <div className={cn('grid grid-cols-8 gap-0.5 pointer-coarse:grid-cols-4', className)}>
      {REACTION_SET.map(({ emoji, word }) => (
        <button
          key={emoji}
          type="button"
          title={word}
          aria-label={word}
          onClick={() => onPick(emoji)}
          className="flex size-8 items-center justify-center rounded-md text-xl outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:size-11 pointer-coarse:text-2xl"
        >
          {emoji}
        </button>
      ))}
    </div>
  )
}
