/**
 * The state of a permanent over its picture, in small marks at the corners: the number of damage, the counters and what
 * is attached at the foot (where a card prints its artist line), the identity and combat marks at the head (over the
 * mana cost, which a permanent no longer needs), a sick permanent as a small icon and a slight dim, and the current
 * power and toughness or loyalty on the stat box. Nothing is drawn over the art or the rules text beyond a mark's size.
 */
import { Hourglass, Link as LinkIcon, Link2, Shield, Unlink } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import { counterChips, statCounterOf, statusChips } from './cardModel'
import type { ChipTone, CombatRole, CounterChip, Links } from './cardModel'
import { CARD_CORNER } from '@/features/cards/CardImage'
import { SIZE } from './cardSize'
import { roomFor, untold } from './attachMarks'
import { DoorMarks } from './DoorMarks'
import { DOING_LINE_PX, DoingMarks } from './DoingMarks'
import { fontPx, GrantMarks } from './GrantMarks'
import { counterMarks } from './counterMarks'
import { isUnattached } from '@/play/hosts'
import type { CardSize } from './cardSize'
import { HandMarks } from './HandMarks'
import { ByHandMark } from './manual/ByHand'
import { ReadMark } from './manual/ReadMark'
import { markPx } from './markLayout'
import { GlyphMark, statusGlyph } from './narrowMarks'
import { statBadge } from './overlay'
import { usePrinted } from './printed'
import type { CardNote } from './prompt/marks'

// The foot stack grows up from the bottom left corner (the artist line), the head stack down from the top right one
// (the mana cost). A picture that lies on its side has turned a quarter clockwise, so the corners moved with it; its
// stat box is at the bottom left.
const CORNER = {
  upright: {
    foot: 'bottom-[2.5%] left-[3%] flex-col-reverse items-start',
    // Only the line beside the stat box gives way to it.
    marks: 'w-full flex-col-reverse items-start [&>*:first-child]:max-w-[66%]',
    head: 'top-[1.5%] right-[3%] max-w-[70%] flex-col items-end',
  },
  turned: {
    foot: 'top-[3%] left-[2.5%] flex-col items-start',
    marks: 'max-w-[66%] flex-col items-start',
    head: 'right-[2.5%] bottom-[3%] max-w-[70%] flex-col-reverse items-end',
  },
}
// The share of a face's width that the foot stack may take, clear of the stat box: 66 % of the 94 % between the edges.
const FOOT_SHARE = 0.62
// The share of a face's height the foot stack may take, and the share it may take with the marks of `doing.ts` over it.
const FOOT_HEIGHT = 0.4
const STATE_HEIGHT = 0.6
// The head column takes 70 % of the face's width; the "By hand" mark with its word is 70 px wide, so a narrower head shows the icon.
const HEAD_SHARE = 0.7
const BY_HAND_WORD_PX = 70
/**
 * The narrowest face that draws marks: its head column holds the smallest head mark, a 24 px by-hand or read icon.
 * The 16 and 20 px pictures of a zone chip, a stack chip or a top card are pictures alone.
 */
export const MARKS_MIN_PX = Math.ceil(24 / HEAD_SHARE)
// A damage, counter or link mark is a line of the page's 24 px and the 2 px gap under it high.
const OTHER_MARK_PX = 26
// The power/toughness or loyalty box at the bottom right, which lies at the bottom left once turned.
const STAT_BOX = { upright: 'right-[3%] bottom-[2.5%]', turned: 'bottom-[3%] left-[2.5%]' }

const MARK =
  'flex h-fit max-w-full items-center gap-0.5 rounded-sm px-1 leading-4 font-semibold whitespace-nowrap shadow-sm'

const TONE: Record<ChipTone, string> = {
  plain: 'bg-foreground text-background',
  danger: 'bg-destructive text-background',
}

const COUNTER_TONE: Record<CounterChip['tone'], string> = {
  up: 'bg-support-verified text-background',
  down: 'bg-destructive text-background',
  plain: 'bg-foreground text-background',
}

/** What the overlay reads. */
export interface OverlayProps {
  object: ObjectView
  role: CombatRole | null
  size: CardSize
  turned: boolean
  note?: CardNote | undefined
  links?: Links | undefined
  /** The card is face up to every seat (`revealedPlace`): a "Revealed" mark at the foot. */
  revealed?: boolean
  /** The note a seat put on the card (`ObjectView.note`): its first words at the foot. */
  handNote?: string | undefined
  /** The face stands for a pile, whose count lies over its lower left corner. */
  stacked?: boolean
  /** The drawn width of the face in px: it decides how many marks the foot stack has room for. */
  width: number
}

/** The marks over a picture, or over the back of a face-down card. */
export function Overlay({
  object,
  role,
  size,
  turned,
  note,
  links,
  revealed = false,
  handNote,
  stacked = false,
  width,
}: OverlayProps) {
  const text = SIZE[size].text
  const printed = usePrinted(object)
  if (width < MARKS_MIN_PX) return null
  const badge = statBadge(object, printed, statCounterOf(object))
  const manual = object.manual ?? []
  const granted = object.granted ?? []
  const chips = statusChips(object, role)
  const damage = chips.find((chip) => chip.kind === 'damage')
  const sick = chips.some((chip) => chip.kind === 'sick')
  const head = chips.filter((chip) => chip.kind === 'role' || chip.kind === 'identity')
  const allCounters = counterChips(object)
  const host = links?.host
  const carried = links?.attaches ?? []
  const corner = CORNER[turned ? 'turned' : 'upright']
  const unattached = isUnattached(object)
  const paired = object.paired_with !== undefined
  const doors = links?.doors
  const protector = links?.protector
  const hasFoot =
    damage !== undefined ||
    allCounters.length > 0 ||
    host !== undefined ||
    protector !== undefined ||
    carried.length > 0 ||
    unattached ||
    paired ||
    doors !== undefined ||
    revealed ||
    handNote !== undefined
  const footWidth = width * FOOT_SHARE
  const height = turned ? (width * 5) / 7 : (width * 7) / 5
  const footRoom = Math.floor((height * FOOT_HEIGHT) / DOING_LINE_PX)
  const counters = counterMarks(allCounters, {
    span: footWidth,
    rows: footRoom - (damage === undefined ? 0 : 1) - (host === undefined ? 0 : 1),
    fontPx: fontPx(text),
    single: true,
  })
  // The marks of the attachments get the lines of the foot stack that the damage, counters and links leave.
  const others =
    (damage === undefined ? 0 : 1) +
    counters.length +
    (host === undefined ? 0 : 1) +
    (protector === undefined ? 0 : 1) +
    (unattached ? 1 : 0) +
    (paired ? 1 : 0) +
    (doors === undefined ? 0 : 2) +
    (revealed ? 1 : 0) +
    (handNote === undefined ? 0 : 1)
  const room = roomFor(height, others * OTHER_MARK_PX)
  // A mark of an attachment that is drawn in words says its restriction itself; one drawn as a count leaves it to ours.
  const written = carried.length > 0 && size !== 'compact' && room >= 2
  const attached = new Set(carried.map((attach) => attach.id))
  const doings = (links?.doing ?? []).filter(
    (one) =>
      !(
        written &&
        one.kind === 'restrict' &&
        (one.ids ?? []).length > 0 &&
        (one.ids ?? []).every((id) => attached.has(id))
      ),
  )
  const attaches = untold(carried, {
    owner: doings.some((one) => one.kind === 'owner'),
    restrictions: !written && doings.some((one) => one.kind === 'restrict'),
  })
  // Beside the stat box of an upright card a mark would be cut, so without a foot stack to stand on it clears that line.
  const lifted = doings.length > 0 && !hasFoot && badge !== null && !turned
  const footLines = hasFoot ? Math.min(footRoom, others + (attaches.length > 0 ? 1 : 0)) : lifted ? 1 : 0
  // Two lines at least, so the first mark can write its words whole.
  const doingLines = Math.max(2, Math.floor((height * STATE_HEIGHT) / DOING_LINE_PX) - footLines)
  const hasHead =
    head.length > 0 ||
    granted.length > 0 ||
    sick ||
    manual.length > 0 ||
    object.read === true ||
    note?.label !== undefined
  return (
    <span data-slot="card-overlay" className="pointer-events-none absolute inset-0">
      {sick ? (
        <span
          aria-hidden="true"
          data-slot="card-dim"
          className={cn('absolute inset-0 bg-background/25', CARD_CORNER)}
        />
      ) : null}
      {hasFoot || doings.length > 0 ? (
        <span data-slot="card-foot-stack" className={cn('absolute flex w-[94%] gap-0.5', corner.foot)}>
          {/* The count of a pile lies over the corner: its marks stand above it. */}
          {stacked && !lifted && !turned ? <span aria-hidden="true" className="h-3 shrink-0" /> : null}
          {hasFoot ? (
            <span
              data-slot="card-marks-foot"
              style={{ maxHeight: height * FOOT_HEIGHT }}
              className={cn('flex gap-0.5 overflow-hidden', corner.marks)}
            >
              {/* What the table put on the card comes first, so it is the line that stays at the foot. */}
              <HandMarks
                revealed={revealed}
                note={handNote}
                small={size === 'compact'}
                footWidth={footWidth}
                text={text}
              />
              {damage === undefined ? null : (
                <span
                  data-slot="card-status"
                  data-tone={damage.tone}
                  className={cn(MARK, TONE[damage.tone], text)}
                >
                  {damage.label}
                </span>
              )}
              {counters.map((mark) => (
                <span
                  key={mark.key}
                  data-slot={mark.more === true ? 'card-counters-more' : 'card-counter'}
                  data-tone={mark.tone}
                  title={mark.words}
                  className={cn(MARK, COUNTER_TONE[mark.tone], text)}
                >
                  {mark.text}
                </span>
              ))}
              {host === undefined ? null : (
                <span
                  data-slot="card-attached-to"
                  className={cn(MARK, 'border border-foreground bg-background text-foreground', text)}
                >
                  <Link2 aria-hidden="true" className="size-3 shrink-0" />
                  {size === 'compact' ? null : <span className="truncate">{host}</span>}
                </span>
              )}
              {protector === undefined ? null : (
                <span
                  data-slot="card-protector"
                  title={`Protected by ${protector}`}
                  className={cn(MARK, 'border border-foreground bg-background text-foreground', text)}
                >
                  <Shield aria-hidden="true" className="size-3 shrink-0" />
                  {size === 'compact' ? null : <span className="truncate">{protector}</span>}
                </span>
              )}
              <GrantMarks
                attaches={attaches}
                compact={size === 'compact'}
                room={room}
                span={width * FOOT_SHARE}
                up={!turned}
                text={text}
              />
              {paired ? (
                <span
                  data-slot="card-paired"
                  className={cn(MARK, 'border border-foreground bg-background text-foreground', text)}
                >
                  <LinkIcon aria-hidden="true" className="size-3 shrink-0" />
                  <span className={cn('truncate', size === 'compact' && 'sr-only')}>Paired</span>
                </span>
              ) : null}
              {doors === undefined ? null : (
                <DoorMarks doors={doors} compact={size === 'compact'} text={text} spot="foot" />
              )}
              {unattached ? (
                <span
                  data-slot="card-unattached"
                  className={cn(
                    MARK,
                    'border border-dashed border-foreground bg-background text-foreground',
                    text,
                  )}
                >
                  <Unlink aria-hidden="true" className="size-3 shrink-0" />
                  <span className={cn('truncate', size === 'compact' && 'sr-only')}>Unattached</span>
                </span>
              ) : null}
            </span>
          ) : lifted ? (
            <span aria-hidden="true" className="h-5 shrink-0" />
          ) : null}
          <DoingMarks doings={doings} lines={doingLines} span={width * 0.94} text={text} />
        </span>
      ) : null}
      {hasHead ? (
        <span
          data-slot="card-marks-head"
          className={cn('absolute flex max-h-[34%] gap-0.5 overflow-hidden', corner.head)}
        >
          <ByHandMark
            object={object}
            spot="corner"
            compact={size === 'compact' || width * HEAD_SHARE < BY_HAND_WORD_PX}
            text={text}
          />
          <ReadMark
            object={object}
            spot="corner"
            compact={size === 'compact' || width * HEAD_SHARE < BY_HAND_WORD_PX}
            text={text}
          />
          {sick ? (
            <span
              data-slot="card-sick"
              className="grid size-4 place-items-center rounded-full bg-foreground text-background shadow-sm"
            >
              <Hourglass aria-hidden="true" className="size-2.5" />
              <span className="sr-only">Summoning sick</span>
            </span>
          ) : null}
          {head.map((chip) =>
            // A word wider than the head would be cut at the edge of the card: its sign stands for it.
            markPx(chip.label, fontPx(text)) > width * HEAD_SHARE ? (
              <GlyphMark
                key={chip.label}
                glyph={statusGlyph(chip)}
                slot="card-status"
                tone={chip.tone}
                className={cn('shadow-sm', TONE[chip.tone], text)}
              />
            ) : (
              <span
                key={chip.label}
                data-slot="card-status"
                data-tone={chip.tone}
                className={cn(MARK, TONE[chip.tone], text)}
              >
                {chip.label}
              </span>
            ),
          )}
          {granted.map((what) => (
            <span
              key={what}
              data-slot="card-granted"
              title={`Given by hand: ${what}`}
              className={cn(MARK, 'bg-secondary text-secondary-foreground', text)}
            >
              <span className="truncate">+ {what}</span>
            </span>
          ))}
          {note?.label === undefined ? null : (
            <span data-slot="card-note" className={cn(MARK, 'bg-primary text-primary-foreground', text)}>
              <span className="truncate">{note.label}</span>
            </span>
          )}
        </span>
      ) : null}
      {badge === null ? null : (
        <span
          data-slot={`card-${badge.kind}`}
          data-modified={badge.modified ?? undefined}
          className={cn(
            'absolute rounded-md border px-1.5 leading-snug font-bold tabular-nums shadow-sm',
            SIZE[size].name,
            turned ? STAT_BOX.turned : STAT_BOX.upright,
            badge.modified === 'up'
              ? 'border-background bg-support-verified text-background'
              : badge.modified === 'down'
                ? 'border-background bg-destructive text-background'
                : 'border-background bg-foreground text-background',
          )}
        >
          {badge.text}
        </span>
      )}
    </span>
  )
}
