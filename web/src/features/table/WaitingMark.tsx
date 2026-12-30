import { MessageCircleMore } from 'lucide-react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { useSeatNamer } from './names'
import { useIsReplay } from './tableOptions'
import { waitingMarkText } from './waitingMarkText'

/** What the mark on a seat says, or null when the game does not wait on it. */
export function useWaitedOn(seat: PlayerId): string | null {
  const name = useSeatNamer()
  const replay = useIsReplay()
  return usePlay((state) => (replay ? null : waitingMarkText(state, seat, name)))
}

/**
 * The mark beside the name of a pod or tile whose player the game waits on, at a table of three or more: a speech
 * bubble with dots, named in words for a reader and in its tooltip, so it is never colour alone.
 */
export function WaitingMark({ seat, className }: { seat: PlayerId; className?: string }) {
  const text = useWaitedOn(seat)
  if (text === null) return null
  return (
    <span
      role="img"
      aria-label={text}
      title={text}
      data-slot="waiting-mark"
      className={cn('inline-flex shrink-0 items-center text-foreground', className)}
    >
      <MessageCircleMore aria-hidden="true" className="size-3.5" />
    </span>
  )
}
