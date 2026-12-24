import type { CoachMark } from '@/features/learn/anchors'
import { useState } from 'react'
import type { CSSProperties } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { TopFace } from './TopFace'
import { LEGAL_RING, LegalBadge, ZONE_ICON } from './PodParts'
import { emptyLabel, zoneLabel, zoneOpenLabel, zoneTitle } from './podFigures'
import { useLegalCount } from './prompt/marks'
import { usePreviewHandlers } from './usePreviewHandlers'
import { ZoneDialog } from './ZoneButton'
import type { ListedZone } from './ZoneButton'

interface ZonePictureProps {
  zone: ListedZone
  /** The seat the zone belongs to, in the title of the list. */
  owner: string
  /** The cards in the zone, oldest first; the last is on top. */
  ids: readonly ObjectId[]
  /** The picture's box in px. */
  width: number
  height: number
  /** The coach's anchor of the picture, if any. */
  coach?: CoachMark | undefined
}

const NONE: readonly ObjectId[] = []

const BOX = 'relative grid h-(--card-h) w-(--card-w) shrink-0 place-items-center rounded-md'

const boxStyle = (width: number, height: number): CSSProperties =>
  ({ '--card-w': `${width}px`, '--card-h': `${height}px` }) as CSSProperties

/** An empty zone: a faint outline with the zone's icon and name, and no picture. */
function EmptyZone({ zone, width, height, coach }: Omit<ZonePictureProps, 'owner' | 'ids'>) {
  const Icon = ZONE_ICON[zone]
  const label = zoneLabel(zone, 0)
  return (
    <button
      type="button"
      disabled
      aria-label={label}
      title={label}
      data-zone={zone}
      data-empty="true"
      {...coach}
      style={boxStyle(width, height)}
      className={cn(
        BOX,
        'content-center justify-items-center gap-1 border border-dashed border-border-strong/60 text-muted-foreground',
      )}
    >
      <Icon aria-hidden="true" className="size-4" />
      <span aria-hidden="true" className="text-xs leading-4">
        {emptyLabel(zone, width)}
      </span>
    </button>
  )
}

/** A zone with cards: the picture of the top one with the zone's icon and the count in its corner. */
function FilledZone({ zone, owner, ids, width, height, coach }: ZonePictureProps) {
  const [open, setOpen] = useState(false)
  const topId = ids.at(-1) ?? 0
  const name = usePlay((state) => state.objectsById[topId]?.name)
  const handlers = usePreviewHandlers(topId, () => setOpen(true))
  const Icon = ZONE_ICON[zone]
  const legal = useLegalCount(zone === 'command' || zone === 'hand' ? NONE : ids)
  return (
    <>
      <button
        type="button"
        aria-haspopup="dialog"
        aria-label={zoneOpenLabel(zone, ids.length, legal)}
        title={zoneTitle(zone, ids.length, legal, name)}
        data-zone={zone}
        data-legal={legal > 0 ? legal : undefined}
        data-top={topId}
        {...coach}
        style={boxStyle(width, height)}
        {...handlers}
        className={cn(
          BOX,
          'ring-1 ring-foreground/15 outline-offset-2 outline-primary transition-shadow hover:ring-2 hover:ring-foreground/40 focus-visible:outline-2 motion-reduce:transition-none',
          name === undefined && 'bg-muted',
          // The count lies where the top card has its numbers: one of the two is drawn.
          '[&_:is([data-slot=card-pt],[data-slot=card-loyalty],[data-slot=card-defense])]:invisible',
          legal > 0 && LEGAL_RING,
        )}
      >
        <TopFace id={topId} width={width} />
        <span
          aria-hidden="true"
          data-slot="zone-count"
          className="absolute inset-x-0 bottom-0 flex h-5 items-center justify-center gap-1 rounded-b-md bg-black/75 text-xs font-semibold text-white tabular-nums"
        >
          <Icon className="size-3" />
          {ids.length}
        </span>
        {legal > 0 ? <LegalBadge /> : null}
      </button>
      <ZoneDialog zone={zone} owner={owner} ids={ids} open={open} onOpenChange={setOpen} />
    </>
  )
}

/**
 * A zone drawn as the picture of its top card with the count in a corner. A press opens the list of every card and
 * hover or focus previews the top card. An empty zone is a faint outline with the zone's name and no picture. A token
 * or a card without a picture source draws its text face, as on the board.
 */
export function ZonePicture(props: ZonePictureProps) {
  return props.ids.length === 0 ? <EmptyZone {...props} /> : <FilledZone {...props} />
}
