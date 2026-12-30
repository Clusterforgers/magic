import { StarIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { FavouriteGif } from '@/protocol/generated'
import { gifName } from './gifName'
import { toggleFavourite, useIsFavourite } from './keptGifs'

/**
 * The star that makes a GIF a favourite and takes it back. It lies over a corner of the picture (`className` says
 * which); under a finger it takes 44 px of it, so a press beside the star's drawing does not send the GIF.
 */
export function StarGif({ kept, className }: { kept: FavouriteGif; className?: string }) {
  const starred = useIsFavourite(kept.gif.id)
  const name = gifName(kept.gif)
  const label = starred ? `Remove ${name} from your favourites` : `Add ${name} to your favourites`
  return (
    <button
      type="button"
      aria-pressed={starred}
      aria-label={label}
      title={label}
      onClick={() => toggleFavourite(kept)}
      className={cn(
        'group/star flex size-7 items-center justify-center outline-none pointer-coarse:size-11',
        !starred && 'pointer-fine:opacity-0 focus-visible:opacity-100 group-hover/gif:opacity-100',
        className,
      )}
    >
      <span className="flex size-6 items-center justify-center rounded-full bg-popover/85 text-popover-foreground outline-primary group-focus-visible/star:outline-2 pointer-coarse:size-7">
        <StarIcon aria-hidden="true" className={cn('size-4', starred && 'fill-current text-warning')} />
      </span>
    </button>
  )
}
