/**
 * A seat's deck as the viewer may look through it (`DeckPictures.decks`, `deckLists.ts`): the viewer's own and every
 * public list (an unchanged precon, the open-deck house rule) whole by group with their pictures, of a hidden deck only
 * its command zone, and the tokens the listed cards make. Opened from the seat's library chip and the table menu.
 */
import { memo, useEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { whenIdle } from '@/features/cards/prefetch'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId, SeatList } from '@/protocol/generated'
import { hasMore, listOf, listWords, seenOf } from './deckLists'
import { lazyPart } from './lazyPart'
import { useSeatNamer, useViewerSeat } from './names'
import { DENSITY, libraryTone, ZONE_ICON } from './PodParts'
import type { ChipDensity } from './PodParts'
import { libraryLabel, libraryLevel } from './podFigures'
import { playerOf } from './selectors'

/** The list of `seat` as the server last told it, or null. */
function useSeatList(seat: PlayerId): SeatList | null {
  return usePlay((state) => listOf(state.deckLists, seat))
}

// The list is opened by a press: its code loads apart from the table, once the table is idle.
const BODY = lazyPart(() => import('./DeckListBody').then((module) => module.ListBody))

interface DeckListDialogProps {
  seat: PlayerId
  open: boolean
  onOpenChange: (open: boolean) => void
  /** What stands above the list: the zones and marks of a pod too low to show them, chips that say their words. */
  head?: ReactNode
}

/** The dialog of a seat's list; nothing while the server told none for it. */
export function DeckListDialog({ seat, open, onOpenChange, head }: DeckListDialogProps) {
  const list = useSeatList(seat)
  const name = useSeatNamer()(seat)
  const own = useViewerSeat() === seat
  const marks = usePlay((state) => state.seenCards)
  const seen = useMemo(() => seenOf(marks, seat), [marks, seat])
  useEffect(() => void BODY.load().catch(() => undefined), [])
  const title = useRef<HTMLHeadingElement>(null)
  if (list === null) return null
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      {/* A focused card shows its large picture, which would lie over the list the moment it opens. */}
      <DialogContent data-slot="deck-list-dialog" initialFocus={title}>
        <DialogTitle ref={title} tabIndex={-1} className="outline-none">
          {own ? 'Your deck' : `${name}’s deck`}
        </DialogTitle>
        <DialogDescription>{listWords(list, name, own)}</DialogDescription>
        {head === undefined ? (
          <BODY.Part list={list} seen={seen} owner={own ? 'you' : name} />
        ) : (
          // Beside the cards, so a low window shows the top of both.
          <div className="grid gap-4 sm:grid-cols-[12rem_minmax(0,1fr)]">
            <div data-slot="pod-all" className="flex flex-col gap-1 text-sm">
              {head}
            </div>
            <div className="flex min-w-0 flex-col gap-4">
              <BODY.Part list={list} seen={seen} owner={own ? 'you' : name} />
            </div>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}

const opensWords = (list: SeatList, owner: string): string =>
  list.whole ? `open ${owner}’s deck list` : `open what is public of ${owner}’s deck`

/** Whether the seat is out of the game: an empty library cannot hurt it any more. */
const useIsOut = (seat: PlayerId): boolean =>
  usePlay((state) => (playerOf(state, seat)?.lost ?? null) !== null)

interface LibraryChipProps {
  seat: PlayerId
  owner: string
  count: number
  density: ChipDensity
}

/**
 * A seat's library figure. Where the viewer may look through more of the deck than its pod shows (its own list, a
 * public list, or tokens its commander makes), it is a button that opens the list; else a plain figure.
 */
export const LibraryChip = memo(function LibraryChip({ seat, owner, count, density }: LibraryChipProps) {
  const list = useSeatList(seat)
  const out = useIsOut(seat)
  const [open, setOpen] = useState(false)
  useEffect(() => whenIdle(() => void BODY.load().catch(() => undefined)), [])
  const Icon = ZONE_ICON.library
  const label = libraryLabel(count, out)
  if (!hasMore(list)) {
    return (
      <span
        role="img"
        aria-label={label}
        title={label}
        data-zone="library"
        data-give={libraryLevel(count, out) === 'plain' ? '1' : undefined}
        className={cn(DENSITY[density].chip, libraryTone(count, out))}
      >
        <Icon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
        <span aria-hidden="true" className="tabular-nums">
          {count}
        </span>
      </span>
    )
  }
  return (
    <>
      <Button
        variant={density === 'tile' ? 'ghost' : 'outline'}
        size="xs"
        aria-haspopup="dialog"
        aria-label={`${label}, ${opensWords(list, owner)}`}
        title={`${label} · Deck list`}
        data-zone="library"
        // The list is one press away on every pod: its chip is among the last to give way.
        data-give="-1"
        data-list={list.whole ? 'whole' : 'public'}
        onClick={() => setOpen(true)}
        className={cn(
          'min-w-0 text-xs',
          density === 'panel' ? 'gap-1 px-1.5' : 'gap-0.5 px-0.5',
          // Beside the zone chips of a line it keeps a finger's 44 px, as they do (`ZoneButton`).
          density === 'line' && 'pointer-coarse:min-w-11',
          libraryLevel(count, out) !== 'plain' && libraryTone(count, out),
        )}
      >
        <Icon aria-hidden="true" className={DENSITY[density].icon} />
        <span aria-hidden="true" className="tabular-nums">
          {count}
        </span>
      </Button>
      <DeckListDialog seat={seat} open={open} onOpenChange={setOpen} />
    </>
  )
})

/**
 * The library of a seat beside its tile in the strip, where the tile is one button and can hold none: a press opens the
 * list at once, at every table size. `line`: a strip one line high, whose count only the name tells.
 */
export function TileLibrary({ seat, line = false }: { seat: PlayerId; line?: boolean }) {
  const list = useSeatList(seat)
  const out = useIsOut(seat)
  const owner = useSeatNamer()(seat)
  const count = usePlay((state) => playerOf(state, seat)?.library.count ?? 0)
  const [open, setOpen] = useState(false)
  useEffect(() => whenIdle(() => void BODY.load().catch(() => undefined)), [])
  if (!hasMore(list)) return null
  const Icon = ZONE_ICON.library
  const label = libraryLabel(count, out)
  return (
    <>
      <button
        type="button"
        aria-haspopup="dialog"
        aria-label={`${label}, ${opensWords(list, owner)}`}
        title={`${label} · Deck list`}
        data-zone="library"
        data-list={list.whole ? 'whole' : 'public'}
        onClick={() => setOpen(true)}
        className={cn(
          'grid h-full w-8 shrink-0 pointer-coarse:w-11 content-center justify-items-center gap-0.5 rounded-lg plaque text-xs font-medium tabular-nums ring-1 ring-foreground/10 outline-none hover:brightness-125 focus-visible:ring-3 focus-visible:ring-foreground',
          libraryTone(count, out),
        )}
      >
        <Icon aria-hidden="true" className="size-4" />
        {line ? null : <span aria-hidden="true">{count}</span>}
      </button>
      <DeckListDialog seat={seat} open={open} onOpenChange={setOpen} />
    </>
  )
}

/** The table menu's buttons, one for each seat with a list to look through; nothing while there is none. */
export function DeckListMenu({ onPick }: { onPick: (seat: PlayerId) => void }) {
  const lists = usePlay((state) => state.deckLists)
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const shown = lists.filter(hasMore)
  if (shown.length === 0) return null
  return (
    <div role="group" aria-label="Deck lists" className="flex flex-wrap gap-2">
      {shown.map((list) => (
        <Button
          key={list.seat}
          size="sm"
          variant="outline"
          aria-haspopup="dialog"
          data-seat={list.seat}
          onClick={() => onPick(list.seat)}
        >
          {list.seat === viewer ? 'Your deck' : `${name(list.seat)}’s deck`}
        </Button>
      ))}
    </div>
  )
}
