import { useStore } from 'zustand'
import type { FavouriteGif } from '@/protocol/generated'
import { GifRow } from './GifRow'
import { keptGifs, useOpenKept } from './keptGifs'
import { useGifPictures } from './useGifPictures'
import { usePicturesAtOnce, useSendGif } from './useSendGif'

/** How many GIFs the row holds. */
const IN_ROW = 12

/** The last used, then the favourites, each GIF once. */
function rowOf(used: readonly FavouriteGif[], favourites: readonly FavouriteGif[]): FavouriteGif[] {
  const known = new Set(used.map(({ gif }) => gif.id))
  return [...used, ...favourites.filter(({ gif }) => !known.has(gif.id))].slice(0, IN_ROW)
}

/** The reader's own GIFs in one row over the emoji: a press sends one, so a known GIF needs no search and no window. */
export function OwnGifRow({ onSent }: { onSent(): void }) {
  useOpenKept()
  const { used, favourites } = useStore(keptGifs)
  const send = useSendGif()
  const { blocked, ...pictures } = useGifPictures()
  const atOnce = usePicturesAtOnce()
  return (
    <GifRow
      {...pictures}
      label="Your GIFs"
      gifs={rowOf(used, favourites)}
      pictures={atOnce && !blocked}
      onSend={(kept) => {
        if (send(kept)) onSent()
      }}
    />
  )
}
