import type { CoachMark } from '@/features/learn/anchors'
import { memo, useEffect, useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { cn } from '@/lib/utils'
import type { BossSatchelView, ObjectId } from '@/protocol/generated'
import { lazyPart } from './lazyPart'
import { CountChip, LEGAL_RING, LegalBadge, ZoneMark } from './PodParts'
import type { ChipDensity } from './PodParts'
import {
  cardCount,
  legalWords,
  zoneLabel,
  spokenLabel,
  zoneOpenLabel,
  zoneTitle,
  ZONE_NAME,
} from './podFigures'
import type { ZoneKey } from './podFigures'
import { usePreviewStore } from './preview'
import { useLegalCount } from './prompt/marks'
import { thumbBox, TopFace } from './TopFace'
import { whenIdle } from '@/features/cards/prefetch'
import { useClosesOnPlay } from './useClosesOnPlay'

/** The zones whose cards a pod lists in a dialog: the public ones, and another seat's hand the viewer sees (a teammate's). */
export type ListedZone = Extract<ZoneKey, 'hand' | 'graveyard' | 'exile' | 'command' | 'satchel'>

interface ZoneDialogProps {
  zone: ListedZone
  /** The seat the zone belongs to, in the title of the list. */
  owner: string
  /** The cards in the zone, oldest first. */
  ids: readonly ObjectId[]
  /** A boss's Satchel cards with their reusable or once marks, listed under the cards. */
  marks?: readonly BossSatchelView[]
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** The sentence "2 can be played or used." under the list's title; it reads the marks only while the list is open. */
function LegalLine({ ids }: { ids: readonly ObjectId[] }) {
  const legal = useLegalCount(ids)
  return legal === 0 ? null : <> {legalWords(legal)}.</>
}

// The list is opened by a press: its code loads apart from the table, once the table is idle.
const LIST = lazyPart(() => import('./ZoneList').then((module) => module.ZoneList))

/** Fetches the code of the lists of cards, which a press opens. */
// eslint-disable-next-line react-refresh/only-export-components
export const preloadLists = (): Promise<unknown> => LIST.load()

/** The list of every card of a zone, most recent first, in a dialog, which closes once a card in it is played. */
export function ZoneDialog({ zone, owner, ids, marks, open, onOpenChange }: ZoneDialogProps) {
  const preview = usePreviewStore()
  useEffect(() => whenIdle(() => void preloadLists().catch(() => undefined)), [])
  const name = ZONE_NAME[zone].toLowerCase()
  const change = (next: boolean): void => {
    onOpenChange(next)
    // A card previewed from inside the list would otherwise stay up behind the closed dialog.
    if (!next) preview.dismiss()
  }
  const closes = useClosesOnPlay(open, () => change(false))
  // A hand keeps its own order; a pile lists its most recent card first.
  const shown = useMemo(() => (zone === 'hand' ? ids : [...ids].reverse()), [zone, ids])
  const label = `${owner}'s ${name} cards`
  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogContent {...closes}>
        <DialogTitle>
          {owner}&rsquo;s {name}
        </DialogTitle>
        <DialogDescription>
          {zone === 'hand' ? (
            <>
              {cardCount(ids.length)} in {owner}&rsquo;s hand, shown to you. Only {owner} can play them.
            </>
          ) : (
            <>
              {cardCount(ids.length)}, most recent first.
              <LegalLine ids={ids} />
            </>
          )}
        </DialogDescription>
        <div data-slot={zone === 'hand' ? 'their-hand' : undefined} className="contents">
          <LIST.Part zone={zone} ids={shown} label={label} {...(marks === undefined ? {} : { marks })} />
        </div>
      </DialogContent>
    </Dialog>
  )
}

interface ZoneButtonProps {
  /** The zone whose cards the button lists. */
  zone: ListedZone
  /** The seat the zone belongs to, in the title of the list. */
  owner: string
  /** The cards in the zone, oldest first. */
  ids: readonly ObjectId[]
  /** The panel's chip, or the smaller one of a one-line pod. */
  density?: Exclude<ChipDensity, 'tile'>
  /** More classes for the button, to size it in its row. */
  className?: string
  /** A boss's Satchel cards with their reusable or once marks, listed in the dialog. */
  marks?: readonly BossSatchelView[]
  /** Draws the top card (the commanders) as a small picture beside the figures: the one-line pod's, `wide` for a wide one alone. */
  thumbs?: boolean | 'wide'
  /** The coach's anchor of the button, if any. */
  coach?: CoachMark | undefined
}

const NONE: readonly ObjectId[] = []

/** The width of the small pictures a one-line pod draws beside its zone chips, in px. */
const THUMB_PX = 20
/** The most cards a chip pictures: the top card, or both commanders of a partner pair. */
const THUMB_CARDS = 2

/** The top card of a zone (the commanders of the command zone) as small pictures, partners overlapping. */
function Thumbs({ zone, ids, wide }: { zone: ListedZone; ids: readonly ObjectId[]; wide: boolean }) {
  const shown = zone === 'command' ? ids.slice(0, THUMB_CARDS) : ids.slice(-1)
  if (shown.length === 0) return null
  return (
    <span
      aria-hidden="true"
      data-slot="zone-thumbs"
      className={cn('pointer-events-none flex shrink-0 items-center', wide && '@max-md:hidden')}
    >
      {shown.map((id, at) => (
        <span
          key={id}
          data-thumb={id}
          className={cn('relative block overflow-hidden rounded-[3px]', at > 0 && '-ml-2.5')}
          style={thumbBox(THUMB_PX)}
        >
          <TopFace id={id} width={THUMB_PX} />
        </span>
      ))}
    </span>
  )
}

/**
 * A chip with the zone's icon and count that opens the list of every card in it, most recent first. A graveyard or
 * exile with a card the viewer can play or use now (flashback, an ability) wears the ring of a legal card and a play
 * mark, and says how many in its name, and so does a Satchel; the command zone does not, its commanders are cast from the hand dock.
 */
export const ZoneButton = memo(function ZoneButton({
  zone,
  owner,
  ids,
  density = 'panel',
  className,
  thumbs = false,
  marks,
  coach,
}: ZoneButtonProps) {
  const [open, setOpen] = useState(false)
  // A hand listed here is another seat's: none of its cards is the viewer's to play.
  const legal = useLegalCount(zone === 'command' || zone === 'hand' ? NONE : ids)
  const line = density === 'line'
  return (
    <>
      <Button
        variant="outline"
        size="xs"
        disabled={ids.length === 0}
        aria-haspopup="dialog"
        aria-label={spokenLabel(
          zone,
          ids.length,
          ids.length === 0 ? zoneLabel(zone, 0) : zoneOpenLabel(zone, ids.length, legal),
        )}
        title={zoneTitle(zone, ids.length, legal)}
        data-zone={zone}
        data-none={ids.length === 0 ? '' : undefined}
        data-legal={legal > 0 ? legal : undefined}
        onClick={() => setOpen(true)}
        {...coach}
        className={cn(
          'min-w-0 text-xs',
          // Two chips side by side each keep a finger's 44 px.
          line ? 'gap-0.5 px-0.5 pointer-coarse:min-w-11' : 'gap-1 px-1.5',
          thumbs !== false && 'h-auto py-px',
          legal > 0 && cn('relative', LEGAL_RING),
          className,
        )}
      >
        {thumbs === false ? null : <Thumbs zone={zone} ids={ids} wide={thumbs === 'wide'} />}
        <ZoneMark zone={zone} className={line ? 'size-3.5' : 'size-4'} />{' '}
        <span aria-hidden="true" className="tabular-nums">
          {ids.length}
        </span>
        {legal > 0 ? <LegalBadge className="right-auto -left-1" /> : null}
      </Button>
      <ZoneDialog zone={zone} owner={owner} ids={ids} marks={marks} open={open} onOpenChange={setOpen} />
    </>
  )
})

/** The count of a zone inside a control that opens them all, ringed while a card in it can be played or used. */
export function ZoneFigure({
  zone,
  ids,
  count,
  sign = false,
  coach,
}: {
  zone: ZoneKey
  ids: readonly ObjectId[]
  count: number
  /** Its sign without the word. */
  sign?: boolean
  coach?: CoachMark | undefined
}) {
  const legal = useLegalCount(zone === 'command' ? NONE : ids)
  return (
    <span {...coach} data-legal={legal > 0 ? legal : undefined} className="relative inline-flex">
      <CountChip
        zone={zone}
        count={count}
        density="tile"
        sign={sign}
        className={cn(legal > 0 && cn('rounded-sm', LEGAL_RING))}
      />
      {legal > 0 ? <LegalBadge /> : null}
    </span>
  )
}
