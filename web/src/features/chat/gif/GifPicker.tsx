import { SmileIcon, XIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { useGame, usePlay } from '@/features/game/gameContext'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { askGifs, tellShared } from './klipy'
import type { FoundGif } from './klipy'

/** How long the words rest before they are searched for, in ms, so a word is one request and not one for each letter. */
export const REST_MS = 400

type Shown =
  | { state: 'asking' }
  | { state: 'failed' }
  | { state: 'found'; gifs: readonly FoundGif[]; page: number; more: boolean }

/** Searches KLIPY and sends the GIF that is pressed. `onEmoji` goes back to the emoji, `onClose` closes the picker. */
export function GifPicker({ onEmoji, onClose }: { onEmoji(): void; onClose(): void }) {
  const { session } = useGame()
  const key = usePlay((state) => state.gifKey)
  const [words, setWords] = useState('')
  const [shown, setShown] = useState<Shown>({ state: 'asking' })
  const [page, setPage] = useState(1)

  useEffect(() => {
    if (key === null) return undefined
    const stop = new AbortController()
    const timer = setTimeout(
      () => {
        askGifs(key, words, page, stop.signal).then(
          ({ gifs, more }) =>
            setShown((was) => ({
              state: 'found',
              page,
              more,
              gifs: page > 1 && was.state === 'found' ? [...was.gifs, ...gifs] : gifs,
            })),
          () => {
            if (!stop.signal.aborted) setShown({ state: 'failed' })
          },
        )
      },
      words === '' || page > 1 ? 0 : REST_MS,
    )
    return () => {
      clearTimeout(timer)
      stop.abort()
    }
  }, [key, words, page])

  if (key === null) return null
  return (
    <div role="group" aria-label="GIFs" data-slot="gif-picker" className="flex min-h-0 flex-1 flex-col gap-2">
      <div className="flex shrink-0 gap-1">
        <Input
          type="search"
          value={words}
          maxLength={60}
          autoComplete="off"
          placeholder="Search KLIPY"
          aria-label="Search KLIPY"
          onChange={(event) => {
            setWords(event.target.value)
            setPage(1)
          }}
        />
        <Button
          size="icon"
          variant="ghost"
          title="Emoji"
          aria-label="Back to the emoji"
          className="pointer-coarse:size-11"
          onClick={onEmoji}
        >
          <SmileIcon aria-hidden="true" />
        </Button>
        <Button
          size="icon"
          variant="ghost"
          title="Close"
          aria-label="Close the GIFs"
          className="pointer-coarse:size-11"
          onClick={onClose}
        >
          <XIcon aria-hidden="true" />
        </Button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
        {shown.state === 'found' && shown.gifs.length > 0 ? (
          <ul className="grid grid-cols-[repeat(auto-fill,minmax(5.5rem,1fr))] gap-1">
            {shown.gifs.map(({ small, gif }) => (
              <li key={gif.id}>
                <button
                  type="button"
                  aria-label={gif.title === '' ? 'GIF' : gif.title}
                  title={gif.title}
                  onClick={() => {
                    if (session.sendGif?.(gif) !== true) return
                    tellShared(key, gif, words)
                    onClose()
                  }}
                  className="block w-full overflow-hidden rounded-sm bg-muted outline-primary focus-visible:outline-2"
                >
                  <img
                    src={small.url}
                    alt=""
                    loading="lazy"
                    referrerPolicy="no-referrer"
                    className="h-20 w-full object-cover"
                  />
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p role="status" className="p-2 text-sm text-muted-foreground">
            {shown.state === 'asking'
              ? 'Loading GIFs…'
              : shown.state === 'failed'
                ? 'GIFs cannot be loaded now.'
                : 'No GIF found.'}
          </p>
        )}
        {shown.state === 'found' && shown.more ? (
          <button
            type="button"
            onClick={() => setPage(shown.page + 1)}
            className="mt-1 h-8 w-full rounded-md text-sm text-muted-foreground outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:h-11"
          >
            More GIFs
          </button>
        ) : null}
        <p className="pt-1 text-xs text-muted-foreground">Powered by KLIPY</p>
      </div>
    </div>
  )
}
