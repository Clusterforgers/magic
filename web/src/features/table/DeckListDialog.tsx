/**
 * A seat's deck as the viewer may look through it (`DeckPictures.decks`, `deckLists.ts`): the viewer's own and every
 * public list (an unchanged precon, the open-deck house rule) whole by group with their pictures, of a hidden deck only
 * its command zone, and the tokens the listed cards make. Opened from the seat's library chip and the table menu.
 */
import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { whenIdle } from '@/features/cards/prefetch'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId, SeatList } from '@/protocol/generated'
import { hasMore, listOf, listWords } from './deckLists'
import { lazyPart } from './lazyPart'
import { useSeatNamer, useViewerSeat } from './names'
import { DENSITY, libraryTone, ZONE_ICON } from './PodParts'
import type { ChipDensity } from './PodParts'
import { libraryLabel, libraryLevel } from './podFigures'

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
}

/** The dialog of a seat's list; nothing while the server told none for it. */
export function DeckListDialog({ seat, open, onOpenChange }: DeckListDialogProps) {
  const list = useSeatList(seat)
  const name = useSeatNamer()(seat)
  const own = useViewerSeat() === seat
  useEffect(() => void BODY.load().catch(() => undefined), [])
  if (list === null) return null
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent data-slot="deck-list-dialog">
        <DialogTitle>{own ? 'Your deck' : `${name}’s deck`}</DialogTitle>
        <DialogDescription>{listWords(list, name, own)}</DialogDescription>
        <BODY.Part list={list} owner={own ? 'you' : name} />
      </DialogContent>
    </Dialog>
  )
}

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
export function LibraryChip({ seat, owner, count, density }: LibraryChipProps) {
  const list = useSeatList(seat)
  const [open, setOpen] = useState(false)
  useEffect(() => whenIdle(() => void BODY.load().catch(() => undefined)), [])
  const Icon = ZONE_ICON.library
  const label = libraryLabel(count)
  if (!hasMore(list)) {
    return (
      <span
        role="img"
        aria-label={label}
        title={label}
        data-zone="library"
        data-give={libraryLevel(count) === 'plain' ? '1' : undefined}
        className={cn(DENSITY[density].chip, libraryTone(count))}
      >
        <Icon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
        <span aria-hidden="true" className="tabular-nums">
          {count}
        </span>
      </span>
    )
  }
  const opens = list.whole ? `open ${owner}’s deck list` : `open what is public of ${owner}’s deck`
  return (
    <>
      <Button
        variant={density === 'tile' ? 'ghost' : 'outline'}
        size="xs"
        aria-haspopup="dialog"
        aria-label={`${label}, ${opens}`}
        title={`${label} · Deck list`}
        data-zone="library"
        data-give={libraryLevel(count) === 'plain' ? '1' : undefined}
        data-list={list.whole ? 'whole' : 'public'}
        onClick={() => setOpen(true)}
        className={cn(
          'min-w-0 text-xs',
          density === 'panel' ? 'gap-1 px-1.5' : 'gap-0.5 px-0.5',
          libraryLevel(count) !== 'plain' && libraryTone(count),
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
