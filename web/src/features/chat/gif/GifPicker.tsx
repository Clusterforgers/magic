import { SmileIcon, XIcon } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { useStore } from 'zustand'
import { usePlay } from '@/features/game/gameContext'
import { hasCoarsePointer } from '@/features/table/useCoarsePointer'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useReducedMotion } from '@/hooks/useReducedMotion'
import { useTalkPrefs } from '@/play/talkPrefs'
import type { FavouriteGif } from '@/protocol/generated'
import { GifRow } from './GifRow'
import { GifTile } from './GifTile'
import type { GifTiles } from './GifTile'
import { forgetUsed, keptGifs, toggleFavourite, useKeptProblem, useOpenKept } from './keptGifs'
import type { KeptGifs } from './keptGifs'
import { askGifs, GifLimitError, isAnswered } from './klipy'
import { useGifPictures } from './useGifPictures'
import { usePicturesAtOnce, useSendGif } from './useSendGif'

/** How long the words rest before they are searched for, in ms, so a word is one request and not one for each letter. */
export const REST_MS = 400

type Shown =
  | { state: 'asking' | 'failed' | 'limit'; words: string }
  | { state: 'found'; words: string; gifs: readonly FavouriteGif[]; page: number; more: boolean }

const SAID = {
  asking: 'Loading GIFs…',
  failed: 'GIFs cannot be loaded now.',
  limit: 'KLIPY takes no more searches for now. Your favourites still work.',
}

/** The kept GIFs whose name holds every word of `words`. */
export function namedGifs(gifs: readonly FavouriteGif[], words: string): FavouriteGif[] {
  const wanted = words.toLowerCase().split(/\s+/)
  return gifs.filter(({ gif }) => {
    const name = `${gif.title} ${gif.id}`.toLowerCase()
    return wanted.every((word) => name.includes(word))
  })
}

/** The favourites and the last used, each GIF once: one that is both stands with the favourites. */
function ownOf({ used, favourites }: Pick<KeptGifs, 'used' | 'favourites'>) {
  const known = new Set(favourites.map(({ gif }) => gif.id))
  return { favourites, used: used.filter(({ gif }) => !known.has(gif.id)) }
}

const GRID = 'grid grid-cols-[repeat(auto-fill,minmax(5.5rem,1fr))] gap-1'

/** GIFs under a heading of their own, or `plain` without; `gone` names the ones whose picture is no more. */
function Section({
  title,
  plain = false,
  gifs,
  gone,
  onTakeAway,
  ...tiles
}: GifTiles & {
  title: string
  plain?: boolean
  gifs: readonly FavouriteGif[]
  gone: ReadonlySet<string>
  onTakeAway?: (id: string) => void
}) {
  const [away, setAway] = useState<ReadonlySet<string>>(new Set())
  const here = gifs.filter(({ gif }) => !away.has(gif.id))
  if (here.length === 0) return null
  return (
    <section aria-label={title} className="pb-2">
      {plain ? null : <h3 className="px-1 pb-0.5 text-xs text-muted-foreground">{title}</h3>}
      <ul className={GRID}>
        {here.map((kept) => (
          <GifTile
            key={kept.gif.id}
            {...tiles}
            kept={kept}
            gone={gone.has(kept.gif.id)}
            onTakeAway={
              onTakeAway === undefined
                ? undefined
                : (id) => {
                    onTakeAway(id)
                    setAway((was) => new Set(was).add(id))
                  }
            }
          />
        ))}
      </ul>
    </section>
  )
}

/** Takes a GIF out of the reader's own, wherever it stands. */
function takeAway(id: string): void {
  forgetUsed(id)
  const kept = keptGifs.getState().favourites.find(({ gif }) => gif.id === id)
  if (kept !== undefined) toggleFavourite(kept)
}

/**
 * The reader's own GIFs and the search of KLIPY; a press sends one. `onEmoji` goes back to the emoji, `onClose` closes
 * the picker, `onSent` closes it after a GIF went. While there are own GIFs nothing is asked of KLIPY before a press.
 */
export function GifPicker({
  onEmoji,
  onClose,
  onSent,
}: {
  onEmoji(): void
  onClose(): void
  onSent(): void
}) {
  const key = usePlay((state) => state.gifKey)
  const { gifs: pref } = useTalkPrefs()
  const still = useReducedMotion()
  const atOnce = usePicturesAtOnce()
  const send = useSendGif()
  const [pressed, setPressed] = useState(false)
  const [words, setWords] = useState('')
  const [page, setPage] = useState(1)
  const [popular, setPopular] = useState(false)
  const [shown, setShown] = useState<Shown>({ state: 'asking', words: '' })
  const { blocked, ...pics } = useGifPictures()
  const search = useRef<HTMLInputElement>(null)
  useOpenKept()
  const kept = useStore(keptGifs)
  const problem = useKeptProblem()
  // As they stood when the list came: a star given or taken moves nothing under the pointer.
  const [own, setOwn] = useState<ReturnType<typeof ownOf> | null>(null)
  if (own === null && kept.owner !== undefined && kept.status !== 'loading') setOwn(ownOf(kept))

  useEffect(() => {
    if (!hasCoarsePointer()) search.current?.focus()
  }, [])

  const wanted = words.trim()
  const mine = own === null ? [] : [...own.favourites, ...own.used]
  // What is popular comes by itself only where nothing else is there and nobody chose to see no GIFs.
  const asks =
    key !== null &&
    (wanted !== '' || popular || isAnswered('', 1) || (own !== null && mine.length === 0 && pref !== 'never'))

  useEffect(() => {
    if (!asks) return undefined
    let left = false
    const timer = setTimeout(
      () => {
        askGifs(key, wanted, page).then(
          ({ gifs, more }) => {
            if (left) return
            setShown((was) => ({
              state: 'found',
              words: wanted,
              page,
              more,
              gifs: page > 1 && was.state === 'found' && was.words === wanted ? [...was.gifs, ...gifs] : gifs,
            }))
          },
          (error: unknown) => {
            if (!left) setShown({ state: error instanceof GifLimitError ? 'limit' : 'failed', words: wanted })
          },
        )
      },
      isAnswered(wanted, page) || wanted === '' || page > 1 ? 0 : REST_MS,
    )
    return () => {
      left = true
      clearTimeout(timer)
    }
  }, [asks, key, wanted, page])

  if (key === null) return null
  const onSend = (kept: FavouriteGif): void => {
    if (send(kept, words)) onSent()
  }
  const at = pressed || atOnce
  const tiles = { ...pics, onSend, pictures: at && !blocked }
  const found = wanted === '' ? mine : namedGifs(mine, wanted)
  return (
    <div
      role="group"
      aria-label="GIFs"
      data-slot="gif-picker"
      className="flex min-h-0 flex-1 flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return
        event.preventDefault()
        event.stopPropagation()
        onClose()
      }}
    >
      <div className="flex shrink-0 gap-1">
        <Input
          ref={search}
          type="search"
          value={words}
          maxLength={60}
          autoComplete="off"
          enterKeyHint="search"
          placeholder="Search KLIPY"
          aria-label="Search KLIPY"
          onChange={(event) => {
            setWords(event.target.value)
            setPage(1)
            if (own !== null) setOwn(ownOf(kept))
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
      <p role="status" className="shrink-0 text-sm empty:hidden">
        {problem}
      </p>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
        {wanted === '' ? (
          <>
            <Section title="Favourites" gifs={own?.favourites ?? []} onTakeAway={takeAway} {...tiles} />
            <Section title="Last used" gifs={own?.used ?? []} onTakeAway={takeAway} {...tiles} />
          </>
        ) : (
          <div className="flex items-center gap-2 pb-2">
            {found.every(({ gif }) => pics.gone.has(gif.id)) ? null : (
              <h3 className="text-xs text-muted-foreground">Yours</h3>
            )}
            <GifRow {...tiles} label="Your GIFs" gifs={found} />
          </div>
        )}
        {at || pref === 'never' ? null : (
          <button type="button" onClick={() => setPressed(true)} className={WIDE}>
            Show the pictures
          </button>
        )}
        {blocked ? <p className={SMALL}>The pictures of KLIPY cannot be loaded here.</p> : null}
        {kept.status === 'failed' ? <p className={SMALL}>Your favourites cannot be loaded now.</p> : null}
        {!asks ? (
          own === null ? null : (
            <button type="button" onClick={() => setPopular(true)} className={WIDE}>
              Show what is popular
            </button>
          )
        ) : shown.state === 'found' && shown.gifs.length > 0 ? (
          <>
            <Section
              key={shown.words}
              title={wanted === '' ? 'Popular' : 'Results of KLIPY'}
              plain={wanted !== '' || mine.length === 0}
              gifs={shown.gifs}
              {...tiles}
              pictures={tiles.pictures || (pref === 'press' && !still && !blocked)}
            />
            {shown.more ? (
              <button type="button" onClick={() => setPage(shown.page + 1)} className={WIDE}>
                More GIFs
              </button>
            ) : null}
          </>
        ) : (
          <p role="status" className="p-2 text-sm text-muted-foreground">
            {shown.state === 'found' ? 'No GIF found.' : SAID[shown.state]}
          </p>
        )}
        <p className={SMALL}>Powered by KLIPY</p>
      </div>
    </div>
  )
}

const SMALL = 'pt-1 text-xs text-muted-foreground'
const WIDE =
  'mb-1 h-8 w-full rounded-md text-sm text-muted-foreground outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:h-11'
