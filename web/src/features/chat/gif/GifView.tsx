import { useState } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { useReducedMotion } from '@/hooks/useReducedMotion'
import { useTalkPrefs } from '@/play/talkPrefs'
import type { ChatGif } from '@/protocol/generated'
import { gifWords } from '../chatWords'
import { useOpenKept } from './keptGifs'
import { isMedia } from './media'
import { StarGif } from './StarGif'

/** The tallest a GIF stands in the chat, in px. */
const TALLEST_PX = 160

/**
 * A GIF of the chat, loaded from the service by this browser. Whoever wants none asked, or nothing that moves, gets its
 * words and a press that loads it. The room is known before the picture is there, so the lines stay where they are.
 */
export function GifView({ gif }: { gif: ChatGif }) {
  // Without the service's key there is no picker to find a favourite in again.
  const offered = usePlay((state) => state.gifKey !== null)
  const { gifs } = useTalkPrefs()
  const still = useReducedMotion()
  useOpenKept(false)
  const [pressed, setPressed] = useState(false)
  const [failed, setFailed] = useState(false)
  if (!isMedia(gif.url)) return <span className="text-muted-foreground">{gifWords(gif)}</span>
  const star = (where: string) => (offered ? <StarGif kept={{ gif }} className={where} /> : null)
  if (gifs === 'never' || failed)
    return (
      <span className="group/gif text-muted-foreground">
        {gifWords(gif)}
        {failed ? null : star('inline-flex align-middle')}
      </span>
    )
  if (!pressed && (gifs === 'press' || still))
    return (
      <span className="group/gif">
        <button
          type="button"
          onClick={() => setPressed(true)}
          className="rounded-md border px-2 py-1 text-left outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:min-h-11"
        >
          Show {gifWords(gif)}
        </button>
        {star('inline-flex align-middle')}
      </span>
    )
  const height = Math.min(TALLEST_PX, gif.height)
  return (
    <span
      className="group/gif relative mt-0.5 block max-w-full"
      style={{ width: (gif.width * height) / gif.height }}
    >
      <img
        data-slot="chat-gif"
        src={gif.url}
        alt={gifWords(gif)}
        title={gif.title}
        loading="lazy"
        referrerPolicy="no-referrer"
        onError={() => setFailed(true)}
        className="block w-full rounded-md bg-muted object-contain"
        style={{ aspectRatio: `${gif.width} / ${gif.height}` }}
      />
      {star('absolute right-0 bottom-0')}
    </span>
  )
}
