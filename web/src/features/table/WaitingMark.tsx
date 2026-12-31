import { Hourglass } from 'lucide-react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { useSeatNamer } from './names'
import { SignWord } from './PodParts'
import type { SignRoom } from './PodParts'
import { useIsReplay } from './tableOptions'
import { waitingMarkText } from './waitingMarkText'

/** What the mark on a seat says, or null when the game does not wait on it. */
export function useWaitedOn(seat: PlayerId): string | null {
  const name = useSeatNamer()
  const replay = useIsReplay()
  return usePlay((state) => (replay ? null : waitingMarkText(state, seat, name)))
}

/**
 * The mark beside the name of a pod or tile whose player the game waits on, at a table of three or more: the word
 * "deciding", or an hourglass where the row is tight, with whom and what for in its tooltip and for a screen reader.
 */
export function WaitingMark({
  seat,
  room = 'word',
  className,
}: {
  seat: PlayerId
  room?: SignRoom
  className?: string
}) {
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
      <SignWord word="deciding" room={room} small={<Hourglass aria-hidden="true" className="size-3.5" />} />
    </span>
  )
}
