import { useGame, usePlay } from '@/features/game/gameContext'
import { useReducedMotion } from '@/hooks/useReducedMotion'
import { useTalkPrefs } from '@/play/talkPrefs'
import type { FavouriteGif } from '@/protocol/generated'
import { noteUsed } from './keptGifs'
import { tellShared } from './klipy'

/**
 * Sends a GIF to the table and remembers it as used; false when it could not go. `words` are what it was searched
 * with. Who hides GIFs asks the service for nothing, so it is not told either.
 */
export function useSendGif(): (kept: FavouriteGif, words?: string) => boolean {
  const { session } = useGame()
  const key = usePlay((state) => state.gifKey)
  const { gifs } = useTalkPrefs()
  return (kept, words = '') => {
    if (session.sendGif?.(kept.gif) !== true) return false
    noteUsed(kept)
    if (key !== null && gifs !== 'never') tellShared(key, kept.gif, words)
    return true
  }
}

/** Whether pictures load without a press: neither where the reader chose otherwise nor under reduced motion. */
export function usePicturesAtOnce(): boolean {
  const { gifs } = useTalkPrefs()
  const still = useReducedMotion()
  return gifs === 'show' && !still
}
