import { memo } from 'react'
import { Backpack, Cog, Crown, FerrisWheel, Hand, Library, Play } from 'lucide-react'
import type { ComponentPropsWithoutRef, ComponentType, CSSProperties, ReactNode } from 'react'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import type { DamageLevel } from './commander'
import { libraryLabel, libraryLevel, seatHue, ZONE_SHORT, zoneLabel } from './podFigures'
import { AWAY_MARK } from './presenceText'
import type { ZoneKey } from './podFigures'
import { CardGone, Gravestone } from './zoneSigns'

/** The icon of each zone chip. */
export const ZONE_ICON: Record<ZoneKey, ComponentType<ComponentPropsWithoutRef<'svg'>>> = {
  hand: Hand,
  library: Library,
  graveyard: Gravestone,
  exile: CardGone,
  command: Crown,
  satchel: Backpack,
  attractions: FerrisWheel,
  contraptions: Cog,
}

/** The style that names a seat's hue (`--seat-hue`), which `SEAT_EDGE`, `SEAT_LIFE` and the seat dot paint with. */
export const seatHueStyle = (seat: PlayerId): CSSProperties =>
  ({ '--seat-hue': seatHue(seat) }) as CSSProperties

/** The 2 px top edge of a pod or tile in its seat's colour, so four players tell apart at a glance. */
export const SEAT_EDGE =
  'border-t-2 border-t-[oklch(0.6_0.14_var(--seat-hue))] dark:border-t-[oklch(0.74_0.13_var(--seat-hue))]'

/** A seat's life figure in its seat's colour, light enough on the dark plaque and dark enough on the light one. */
export const SEAT_LIFE =
  'text-[oklch(0.42_0.12_var(--seat-hue))] dark:text-[oklch(0.88_0.09_var(--seat-hue))]'

/** A small dot in the colour of a seat, beside its name. Decoration: the name is always written next to it. */
export function SeatDot({ seat, className }: { seat: PlayerId; className?: string }) {
  return (
    <span
      aria-hidden="true"
      data-slot="seat-dot"
      style={{ '--seat-hue': seatHue(seat) } as CSSProperties}
      className={cn(
        'size-2.5 shrink-0 rounded-full bg-[oklch(0.55_0.16_var(--seat-hue))] dark:bg-[oklch(0.74_0.14_var(--seat-hue))]',
        className,
      )}
    />
  )
}

/**
 * The mark of a zone with a card in it that can be played or used now: a small disc with a play arrow on the corner of
 * the chip or picture, beside the ring of a legal card. Decoration: the chip's name says it in words.
 */
export function LegalBadge({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      data-slot="legal-badge"
      className={cn(
        'pointer-events-none absolute -top-1 -right-1 z-10 grid size-3.5 place-items-center rounded-full bg-primary text-primary-foreground',
        className,
      )}
    >
      <Play className="size-2 fill-current" />
    </span>
  )
}

/** The mark of a seat whose client is gone (`presenceText.isAway`), beside its name: a word, never colour alone. */
export function AwayMark({ className }: { className?: string }) {
  return (
    <span
      data-slot="away-mark"
      className={cn(
        'shrink-0 rounded border border-warning bg-warning/15 px-1 text-xs leading-4 font-semibold text-foreground',
        className,
      )}
    >
      {AWAY_MARK}
    </span>
  )
}

/** The ring a chip or picture with a card to play or use in it wears, as a legal card does (`HIGHLIGHT.legal`). */
export const LEGAL_RING = 'ring-2 ring-primary'

/** The 3 px edge of an opponent's tile on its turn, inside the box; a pod stands in the frame of its board (`TURN_FRAME`). */
export const ACTIVE_EDGE = 'inset-ring-3 inset-ring-turn-them'

/** Your own pod on your turn: the gold glow of `your-turn-cue` with the 3 px gold edge drawn inside (`index.css`). */
export const YOUR_TURN_EDGE = 'your-turn-cue [--cue-edge:3px]'

/** Whose turn a seat has: the viewer's own, another's, or not this seat's. */
export type TurnOf = 'you' | 'them' | null

/** The box of a seat's dot and name. Its room for the plate is there on every turn, so a plate moves nothing. */
export const NAME_PLATE = '-mx-1 flex min-w-0 items-center gap-x-1.5 rounded-sm px-1'

/** The fill of that box while the seat has the turn: the turn colours of the badge in the top bar. */
export const TURN_PLATE = {
  you: 'bg-turn-you text-on-turn-you',
  them: 'bg-turn-them text-on-turn-them',
} as const

/** The frame around the pod and the board of the seat that has the turn; an outline, so it takes no room. */
export const TURN_FRAME = {
  you: 'rounded-xl outline-solid outline-3 outline-turn-you-edge',
  them: 'rounded-xl outline-solid outline-3 outline-turn-them',
} as const

/** The room a sign beside a seat's name has: a word where the name keeps its letters, else the small sign. Every room but `small` holds the word from a width of its own on. */
export type SignRoom = 'word' | 'narrow' | 'shared' | 'small'

/**
 * The room beside `name`: a short one leaves room for a word in all but the tile of a phone; a long one, and one with a chip such as its team's beside it (`chip`), gives way to a word
 * only in a wide row, beside a chip and the figures of a pod of two lines (`figures`) in a wider one still, and beside
 * "Away" no word stands.
 */
export const signRoom = (name: string, away: boolean, chip: boolean, figures = false): SignRoom =>
  away ? 'small' : chip && figures ? 'shared' : chip || name.length > 3 ? 'narrow' : 'word'

/** A word that stands as a sign beside a seat's name, or its small sign `small` where the row is tight (`SignRoom`). */
export function SignWord({ word, small, room }: { word: string; small: ReactNode; room: SignRoom }) {
  return (
    <>
      {room === 'small' ? null : (
        <span
          className={cn(
            'rounded bg-foreground px-1 text-xs leading-4 font-semibold text-background',
            room === 'word' && '@max-[7.75rem]:hidden',
            room === 'narrow' && '@max-[13rem]:hidden',
            // Beside a chip and the figures of the seat on one row (a pod of two lines) only a wider pod has the room.
            room === 'shared' && '@max-[20rem]:hidden',
          )}
        >
          {word}
        </span>
      )}
      <span
        className={cn(
          'inline-flex',
          room === 'word' && '@min-[7.75rem]:hidden',
          room === 'narrow' && '@min-[13rem]:hidden',
          room === 'shared' && '@min-[20rem]:hidden',
        )}
      >
        {small}
      </span>
    </>
  )
}

/**
 * The word beside the name of a seat that holds priority without the turn; no reader of a whole game knew what a dot
 * there meant. Your own pod has none: your buttons say it.
 */
export function PriorityDot({
  label,
  room = 'word',
  className,
}: {
  label: string
  room?: SignRoom
  className?: string
}) {
  return (
    <span
      role="img"
      aria-label={label}
      title={label}
      data-slot="priority-dot"
      className={cn('inline-flex shrink-0 items-center', className)}
    >
      <SignWord
        word="priority"
        room={room}
        small={<span className="size-2.5 rounded-full bg-foreground ring-2 ring-foreground/25" />}
      />
    </span>
  )
}

/** How roomy a chip is: the pod's panel, its one-line form, or the two-line tile of the strip. */
export type ChipDensity = 'panel' | 'line' | 'tile'

/** The size and shape every zone chip shares, the buttons among them. */
export const CHIP =
  'inline-flex min-h-6 min-w-0 items-center justify-center gap-1 rounded-lg text-xs font-medium pointer-coarse:min-h-8'

export const DENSITY: Record<ChipDensity, { chip: string; icon: string }> = {
  panel: { chip: cn(CHIP, 'bg-muted px-1.5'), icon: 'size-4' },
  line: { chip: cn(CHIP, 'gap-0.5 bg-muted px-0.5'), icon: 'size-3.5' },
  // A tile has no room for a chip's own background; its figures sit in a row of their own.
  tile: { chip: 'inline-flex shrink-0 items-center gap-0.5 text-xs font-medium', icon: 'size-3.5' },
}

/** The look of a figure that can end the game by how near it is: muted, the warning tone from 15 of 21, red from 18 and filled red at lethal. */
export const LEVEL_TONE: Record<DamageLevel, string> = {
  plain: 'bg-muted text-muted-foreground',
  warn: 'bg-warning/15 text-warning ring-1 ring-warning/40',
  danger: 'bg-destructive/15 text-destructive ring-1 ring-destructive/50',
  lethal: 'bg-destructive text-white',
}

/** The tone of a library's figure: quiet, or the warning look of a chip that can end the game once it is nearly empty. */
export function libraryTone(count: number, out = false): string {
  const level = libraryLevel(count, out)
  return level === 'plain' ? 'text-muted-foreground' : cn('rounded px-0.5 font-semibold', LEVEL_TONE[level])
}

/** The zones a chip names by their word: their signs alone say nothing to a new player. */
const WORDED: ReadonlySet<ZoneKey> = new Set(['graveyard', 'exile', 'command'])

/** What stands before a zone's count: its short word, or its sign. `terse`: both, of which the row shows one (`podRow.css`). */
export function ZoneMark({
  zone,
  terse = false,
  className,
}: {
  zone: ZoneKey
  terse?: boolean
  className?: string
}) {
  const Icon = ZONE_ICON[zone]
  const word = WORDED.has(zone)
  return (
    <>
      {word ? (
        <span aria-hidden="true" data-words="">
          {ZONE_SHORT[zone]}
        </span>
      ) : null}
      {word && !terse ? null : (
        <Icon aria-hidden="true" data-sign={word ? '' : undefined} className={cn('shrink-0', className)} />
      )}
    </>
  )
}

interface CountChipProps {
  zone: ZoneKey
  count: number
  density?: ChipDensity
  /** The sign alone, in a row that has no room for words and does not measure itself. */
  sign?: boolean
  className?: string
}

/** The number of cards in a zone nobody opens: its mark and the count, named in words ("Hand 7 cards"). */
export const CountChip = memo(function CountChip({
  zone,
  count,
  density = 'panel',
  sign = false,
  className,
}: CountChipProps) {
  const terse = sign || density === 'tile'
  const label = zone === 'library' ? libraryLabel(count) : zoneLabel(zone, count)
  return (
    <span
      role="img"
      aria-label={label}
      title={label}
      data-zone={zone}
      data-terse={terse && WORDED.has(zone) ? '' : undefined}
      data-short={sign ? '' : undefined}
      // An empty pile says the least of a row: it goes first and nothing counts it.
      data-none={count === 0 && (zone === 'graveyard' || zone === 'exile') ? '' : undefined}
      className={cn(
        DENSITY[density].chip,
        zone === 'library' ? libraryTone(count) : 'text-muted-foreground',
        className,
      )}
    >
      <ZoneMark zone={zone} terse={terse} className={DENSITY[density].icon} />
      <span aria-hidden="true" className="tabular-nums">
        {count}
      </span>
    </span>
  )
})
