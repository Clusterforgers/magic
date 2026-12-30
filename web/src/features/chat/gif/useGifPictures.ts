import { useState } from 'react'
import type { GifTiles } from './GifTile'

const NONE: ReadonlySet<string> = new Set()

/** Which pictures did not come, for one opening of the reader's GIFs. */
export interface GifPictures extends Pick<GifTiles, 'onLoad' | 'onFail'> {
  /** The GIFs whose picture is no more. */
  gone: ReadonlySet<string>
  /** Several failed and none came: the service is kept from this browser, and no GIF is gone for that. */
  blocked: boolean
}

/** Follows the pictures of a list of GIFs. */
export function useGifPictures(): GifPictures {
  const [failed, setFailed] = useState(NONE)
  const [loaded, setLoaded] = useState(false)
  const blocked = failed.size > 1 && !loaded
  return {
    gone: blocked ? NONE : failed,
    blocked,
    onLoad: () => setLoaded(true),
    onFail: (id) => setFailed((was) => new Set(was).add(id)),
  }
}
