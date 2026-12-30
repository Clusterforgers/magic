import { XIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { FavouriteGif } from '@/protocol/generated'
import { gifName } from './gifName'
import { StarGif } from './StarGif'

/** What a list of GIFs shows and does. */
export interface GifTiles {
  /** Whether the pictures load; else a tile holds the GIF's name. */
  pictures: boolean
  /** Sends the GIF. */
  onSend(kept: FavouriteGif): void
  /** A picture came. */
  onLoad(): void
  /** The picture of the GIF `id` did not come. */
  onFail(id: string): void
}

/**
 * One GIF of the picker: a press sends it, the star in its corner keeps it. Of a `gone` one the name is left, and
 * `onTakeAway` takes it out of the reader's own.
 */
export function GifTile({
  kept,
  pictures,
  onSend,
  gone,
  onLoad,
  onFail,
  onTakeAway,
}: GifTiles & {
  kept: FavouriteGif
  gone: boolean
  onTakeAway?: ((id: string) => void) | undefined
}) {
  const { gif, small } = kept
  const name = gifName(gif)
  return (
    <li className="group/gif relative">
      <button
        type="button"
        aria-label={gone ? `${name}: gone` : name}
        title={name}
        disabled={gone}
        onClick={() => onSend(kept)}
        className={cn(
          'flex w-full items-center overflow-hidden rounded-sm text-left outline-primary focus-visible:outline-2',
          pictures ? 'h-20 bg-muted' : 'h-10 border hover:bg-muted pointer-coarse:h-11',
        )}
      >
        {pictures && !gone ? (
          <img
            src={small ?? gif.url}
            alt=""
            loading="lazy"
            referrerPolicy="no-referrer"
            onLoad={onLoad}
            onError={() => onFail(gif.id)}
            className="size-full object-cover"
          />
        ) : (
          <span
            className={cn(
              'pr-7 pl-1.5 text-xs pointer-coarse:pr-10',
              pictures ? 'line-clamp-3' : 'line-clamp-2',
              gone && 'text-muted-foreground',
            )}
          >
            {gone ? 'Gone: ' : ''}
            {name}
          </span>
        )}
      </button>
      {gone && onTakeAway !== undefined ? (
        <button
          type="button"
          aria-label={`Take ${name} away`}
          title={`Take ${name} away`}
          onClick={() => onTakeAway(gif.id)}
          className="absolute top-0 right-0 flex size-7 items-center justify-center rounded-md outline-primary focus-visible:outline-2 pointer-coarse:size-11"
        >
          <XIcon aria-hidden="true" className="size-4" />
        </button>
      ) : gone ? null : (
        <StarGif kept={kept} className="absolute top-0 right-0" />
      )}
    </li>
  )
}
