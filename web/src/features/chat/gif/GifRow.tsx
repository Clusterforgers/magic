import type { FavouriteGif } from '@/protocol/generated'
import { gifName } from './gifName'
import type { GifTiles } from './GifTile'

/** Small GIFs in one row that scrolls sideways; a press sends one. A gone one is left out. */
export function GifRow({
  label,
  gifs,
  gone,
  pictures,
  onSend,
  onLoad,
  onFail,
}: GifTiles & { label: string; gifs: readonly FavouriteGif[]; gone: ReadonlySet<string> }) {
  const here = gifs.filter(({ gif }) => !gone.has(gif.id))
  if (here.length === 0) return null
  return (
    <ul
      aria-label={label}
      className="flex min-w-0 flex-1 gap-1 overflow-x-auto overscroll-x-contain [scrollbar-width:none]"
    >
      {here.map((kept) => {
        const name = gifName(kept.gif)
        return (
          <li key={kept.gif.id} className="shrink-0">
            <button
              type="button"
              aria-label={`Send ${name}`}
              title={`Send ${name}`}
              onClick={() => onSend(kept)}
              className="block h-9 w-14 overflow-hidden rounded-sm bg-muted text-left -outline-offset-2 outline-primary focus-visible:outline-2 pointer-coarse:h-11 pointer-coarse:w-16"
            >
              {pictures ? (
                <img
                  src={kept.small ?? kept.gif.url}
                  alt=""
                  loading="lazy"
                  referrerPolicy="no-referrer"
                  onLoad={onLoad}
                  onError={() => onFail(kept.gif.id)}
                  className="size-full object-cover"
                />
              ) : (
                <span className="line-clamp-2 px-1 text-xs">{name}</span>
              )}
            </button>
          </li>
        )
      })}
    </ul>
  )
}
