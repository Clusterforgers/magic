import { EyeIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { seatHueStyle } from '../PodParts'
import { useWatchFrom } from './useWatching'

/**
 * On the pod of a player a spectator may move to (`useWatchable`): an eye in the place and the colour of the seat's dot,
 * so the name keeps its room. `plated` is the pod's name on its plate of the turn, whose own colour it takes.
 */
export function WatchFromButton({
  seat,
  owner,
  plated = false,
}: {
  seat: PlayerId
  owner: string
  plated?: boolean
}) {
  const go = useWatchFrom()
  const words = `Watch from ${owner}'s side`
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      data-slot="watch-from"
      aria-label={words}
      title={words}
      style={seatHueStyle(seat)}
      onClick={(event) => {
        event.stopPropagation()
        go(seat)
      }}
      className={cn(
        'hit-area -mx-1 pointer-coarse:mr-2 pointer-coarse:size-6',
        plated
          ? 'text-current hover:bg-current/15'
          : 'text-[oklch(0.5_0.16_var(--seat-hue))] dark:text-[oklch(0.78_0.14_var(--seat-hue))]',
      )}
    >
      <EyeIcon aria-hidden="true" />
    </Button>
  )
}
