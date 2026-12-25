import { useState } from 'react'
import { useReducedMotion } from '@/hooks/useReducedMotion'
import { useTalkPrefs } from '@/play/talkPrefs'
import type { ChatGif } from '@/protocol/generated'
import { gifWords } from '../chatWords'
import { isMedia } from './media'

/** The tallest a GIF stands in the chat, in px. */
const TALLEST_PX = 160

/**
 * A GIF of the chat, loaded from the service by this browser. Whoever wants none asked, or nothing that moves, gets its
 * words and a press that loads it. The room is known before the picture is there, so the lines stay where they are.
 */
export function GifView({ gif }: { gif: ChatGif }) {
  const { gifs } = useTalkPrefs()
  const still = useReducedMotion()
  const [pressed, setPressed] = useState(false)
  const [failed, setFailed] = useState(false)
  if (gifs === 'never' || failed || !isMedia(gif.url))
    return <span className="text-muted-foreground">{gifWords(gif)}</span>
  if (!pressed && (gifs === 'press' || still))
    return (
      <button
        type="button"
        onClick={() => setPressed(true)}
        className="rounded-md border px-2 py-1 text-left outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:min-h-11"
      >
        Show {gifWords(gif)}
      </button>
    )
  const height = Math.min(TALLEST_PX, gif.height)
  return (
    <img
      data-slot="chat-gif"
      src={gif.url}
      alt={gifWords(gif)}
      title={gif.title}
      loading="lazy"
      referrerPolicy="no-referrer"
      onError={() => setFailed(true)}
      className="mt-0.5 block max-w-full rounded-md bg-muted object-contain"
      style={{ width: (gif.width * height) / gif.height, aspectRatio: `${gif.width} / ${gif.height}` }}
    />
  )
}
