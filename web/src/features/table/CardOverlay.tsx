/**
 * The state of a permanent over its picture, in small marks at the corners: the number of damage, the counters and what
 * is attached at the foot (where a card prints its artist line), the identity and combat marks at the head (over the
 * mana cost, which a permanent no longer needs), a sick permanent as a small icon and a slight dim, and the current
 * power and toughness or loyalty on the stat box. Nothing is drawn over the art or the rules text beyond a mark's size.
 */
import { Hourglass, Link as LinkIcon, Link2, Shield, Unlink } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import { counterChips, foldCounters, statCounterOf, statusChips } from './cardModel'
import type { ChipTone, CombatRole, CounterChip, Links } from './cardModel'
import { CARD_CORNER } from '@/features/cards/CardImage'
import { SIZE } from './cardSize'
import { roomFor, untold } from './attachMarks'
import { DoorMarks } from './DoorMarks'
import { DOING_LINE_PX, DoingMarks } from './DoingMarks'
import { GrantMarks } from './GrantMarks'
import { isUnattached } from '@/play/hosts'
import type { CardSize } from './cardSize'
import { HandMarks } from './HandMarks'
import { markWidth, statWidth } from './faceRoom'
import { GlyphMark, counterGlyph, statusGlyph } from './narrowMarks'
import { ByHandMark } from './manual/ByHand'
import { ReadMark } from './manual/ReadMark'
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
    // The stat box lies in the other corner, so the marks have the whole edge: beside one another, then a second line.
    marks: 'max-w-full flex-row flex-wrap items-start',
    head: 'right-[2.5%] bottom-[3%] max-w-[70%] flex-col-reverse items-end',
    // Over the stat box there is one line, so the signs stand beside one another.
    headUp:
      'top-[1.5%] right-[3%] max-w-[94%] flex-row-reverse items-start [&>*]:h-4 [&>*]:min-w-4 [&>*]:px-0.5',
  },
}
// The share of a face's width that the foot stack may take, clear of the stat box: 66 % of the 94 % between the edges.
const FOOT_SHARE = 0.62
// The share of a face's height the foot stack may take, and the share it may take with the marks of `doing.ts` over it.
const FOOT_HEIGHT = 0.4
const STATE_HEIGHT = 0.6
// The share of a face's width between its edges, and the room (px) a sign with a number needs beside the stat box.
const FACE_SHARE = 0.94
const LEAST_BESIDE_PX = 34
// A sign without a number.
const SIGN_PX = 18
// The share of a face's height the head column may take; it holds two marks at least, and a turned face its whole edge.
const HEAD_HEIGHT = 0.34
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

/** A counter in words: its kind's symbol and how many. */
const counterText = ({ symbol, count }: CounterChip): string => (count === 1 ? symbol : `${symbol} ×${count}`)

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
  // On a small upright face the stat box takes the corner the marks stand in, so they stand on it.
  const above =
    hasFoot && !turned && badge !== null && width * FACE_SHARE - statWidth(badge.text) < LEAST_BESIDE_PX
  // A narrow face on its side has no room for the head column beside the stat box either, so it goes over the box.
  const headUp = turned && badge !== null && width * FACE_SHARE - statWidth(badge.text) < SIGN_PX
  // The head's signs share that one line with the foot stack.
  const headSigns = head.length + (sick ? 1 : 0) + (object.read === true || manual.length > 0 ? 1 : 0)
  const markRoom = above || turned ? width * FACE_SHARE - (headUp ? headSigns * SIGN_PX : 0) : footWidth
  // A mark whose words are wider than its room is drawn as its sign, never cut.
  // A low turned face has one line for all of them, so all are signs when their words are wider than it.
  const inWords =
    !turned ||
    [damage?.label ?? '', ...allCounters.map(counterText)].reduce((sum, one) => sum + markWidth(one), 0) <=
      markRoom
  const damageWords = damage !== undefined && inWords && markWidth(damage.label) <= markRoom
  const height = turned ? (width * 5) / 7 : (width * 7) / 5
  const footRoom = Math.floor((height * FOOT_HEIGHT) / DOING_LINE_PX)
  const { shown: counters, rest: moreCounters } = foldCounters(
    allCounters,
    footRoom - (damage === undefined ? 0 : 1) - (host === undefined ? 0 : 1),
  )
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
  const footLines = hasFoot
    ? Math.min(footRoom, others + (attaches.length > 0 ? 1 : 0)) + (above ? 1 : 0)
    : lifted
      ? 1
      : 0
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
          {/* The mana a source makes lies in this corner too. */}
          {turned ? null : (
            <span
              aria-hidden="true"
              className="hidden h-5 shrink-0 group-has-[[data-slot=mana-strip]]/card:block"
            />
          )}
          {above ? <span aria-hidden="true" className="h-4 shrink-0" /> : null}
          {stacked && !lifted && !turned && !above ? (
            <span aria-hidden="true" className="h-3 shrink-0" />
          ) : null}
          {hasFoot ? (
            <span
              data-slot="card-marks-foot"
              // Whole lines only: a mark that has no room is left out, never cut to a stripe.
              style={{
                maxHeight:
                  Math.max(1, Math.floor((height * FOOT_HEIGHT + 2) / DOING_LINE_PX)) * DOING_LINE_PX - 2,
              }}
              className={cn(
                'flex gap-0.5 overflow-hidden',
                corner.marks,
                above && '[&>*:first-child]:max-w-full',
                // Two signs keep one line, a few px over the edge rather than one of them left out.
                turned && !inWords && others <= 2 && 'w-max max-w-none flex-nowrap',
              )}
            >
              {/* What the table put on the card comes first, so it is the line that stays at the foot. */}
              <HandMarks
                revealed={revealed}
                note={handNote}
                small={size === 'compact'}
                footWidth={footWidth}
                text={text}
              />
              {damage === undefined ? null : !damageWords ? (
                <GlyphMark
                  glyph={statusGlyph(damage)}
                  slot="card-status"
                  tone={damage.tone}
                  className={cn('font-semibold shadow-sm', TONE[damage.tone], text)}
                />
              ) : (
                <span
                  data-slot="card-status"
                  data-tone={damage.tone}
                  className={cn(MARK, TONE[damage.tone], text)}
                >
                  {damage.label}
                </span>
              )}
              {counters.map((counter, at) =>
                !inWords ||
                markWidth(counterText(counter)) + (moreCounters.length > 0 ? 14 : 0) > markRoom ? (
                  <span key={counter.key} className="flex shrink-0 items-center gap-0.5">
                    <GlyphMark
                      glyph={counterGlyph(counter)}
                      slot="card-counter"
                      tone={counter.tone}
                      className={cn('font-semibold shadow-sm', COUNTER_TONE[counter.tone], text)}
                    />
                    {at === counters.length - 1 && moreCounters.length > 0 ? (
                      <span
                        data-slot="card-counters-more"
                        className={cn('rounded-sm bg-foreground px-0.5 leading-4 text-background', text)}
                      >
                        +{moreCounters.length}
                      </span>
                    ) : null}
                  </span>
                ) : (
                  <span
                    key={counter.key}
                    data-slot="card-counter"
                    data-tone={counter.tone}
                    className={cn(MARK, COUNTER_TONE[counter.tone], text)}
                  >
                    <span className="truncate">{counterText(counter)}</span>
                    {at === counters.length - 1 && moreCounters.length > 0 ? (
                      <span data-slot="card-counters-more" className="ml-0.5 shrink-0 font-normal opacity-75">
                        {' '}
                        +{moreCounters.length}
                      </span>
                    ) : null}
                  </span>
                ),
              )}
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
          style={{
            maxHeight: headUp
              ? DOING_LINE_PX - 2
              : turned
                ? height * FACE_SHARE
                : Math.max(height * HEAD_HEIGHT, 2 * OTHER_MARK_PX - 2),
          }}
          className={cn(
            'absolute flex gap-0.5 overflow-hidden',
            // The forecast takes this corner of a low card and says more: what it deals or takes.
            turned && size === 'compact' && 'group-has-[[data-slot=forecast]]/card:hidden',
            headUp ? CORNER.turned.headUp : corner.head,
          )}
        >
          {/* What the card is doing comes first, so it is what stays when the column is full. */}
          {head.map((chip) =>
            markWidth(chip.label) <= width * HEAD_SHARE ? (
              <span
                key={chip.label}
                data-slot="card-status"
                data-tone={chip.tone}
                className={cn(MARK, TONE[chip.tone], text)}
              >
                {chip.label}
              </span>
            ) : (
              <GlyphMark
                key={chip.label}
                glyph={statusGlyph(chip)}
                slot="card-status"
                tone={chip.tone}
                className={cn('font-semibold shadow-sm', TONE[chip.tone], text)}
              />
            ),
          )}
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
