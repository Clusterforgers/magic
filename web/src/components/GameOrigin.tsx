import { Link } from '@tanstack/react-router'
import { HistoryIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { GameOrigin as Origin } from '@/protocol/generated'

/** "From turn 7 of an earlier game", the way back to that place in its replay. */
export function GameOrigin({ from, className }: { from: Origin; className?: string }) {
  return (
    <Link
      to="/replay/$gameId"
      params={{ gameId: from.game }}
      search={{ step: from.step + 1 }}
      data-slot="game-origin"
      title="Open the replay at that moment"
      className={cn(
        'relative hit-area inline-flex min-h-6 w-fit items-center gap-1 text-sm text-muted-foreground underline underline-offset-4 hover:text-foreground',
        className,
      )}
    >
      <HistoryIcon aria-hidden="true" className="size-4 shrink-0" />
      {from.turn === 0 ? 'From the start of an earlier game' : `From turn ${from.turn} of an earlier game`}
    </Link>
  )
}
