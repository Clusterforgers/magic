/**
 * The state of a permanent over its picture, in small marks at the corners: the number of damage, the counters and what
 * is attached at the foot (where a card prints its artist line), the identity and combat marks at the head (over the
 * mana cost, which a permanent no longer needs), a sick permanent as a small icon and a slight dim, and the current
 * power and toughness or loyalty on the stat box. Nothing is drawn over the art or the rules text beyond a mark's size.
 */
import { Hourglass, Link as LinkIcon, Link2, Unlink, UserRoundCheck } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import { counterChips, statCounterOf, statusChips } from './cardModel'
import type { ChipTone, CombatRole, CounterChip, Links } from './cardModel'
import { toldOnce } from './doing'
import { CARD_CORNER } from '@/features/cards/CardImage'
import { SIZE } from './cardSize'
import { counterBoxes, counterMarks } from './counterMarks'
import { DoorMarks } from './DoorMarks'
import { DoingMarks, doingMarks } from './DoingMarks'
import { fontPx, GrantMarks } from './GrantMarks'
import { isUnattached } from '@/play/hosts'
import type { CardSize } from './cardSize'
import { HandMarks, NOTE_TEXT_PX, REVEALED_WORD_PX } from './HandMarks'
import { footRows, MARK_GAP_PX, MARK_ROW_PX, rowsOf, statWidth } from './faceRoom'
import type { MarkBox } from './faceRoom'
import { markPx } from './markLayout'
import { GlyphMark, signPx, statusGlyph } from './narrowMarks'
import { ByHandMark } from './manual/ByHand'
import { ReadMark, readWord } from './manual/ReadMark'
import { noteLead } from './revealed'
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
// The share of a face's height the foot stack (`footRows`) may take with the marks of `doing.ts` over it.
const STATE_HEIGHT = 0.6
// The share of a face's width between its edges, and the room (px) a sign with a number needs beside the stat box.
const FACE_SHARE = 0.94
const LEAST_BESIDE_PX = 34
// The height of the stat box with its gap.
const STAT_BOX_PX = 20
// A sign without a number.
const SIGN_PX = 18
// The share of a face's height the head column may take, and its least height: two marks of 24 px, which a by-hand mark
// is, with their gap. A turned face gives it its whole edge.
const HEAD_HEIGHT = 0.34
const HEAD_LEAST_PX = 50
// The height of a by-hand or read mark of the head column, and the width of a read mark as low as the other signs.
const HEAD_MARK_PX = 24
const READ_SIGN_PX = 20
// The head column takes 70 % of the face's width; the "By hand" mark with its word is 70 px wide, so a narrower head shows the icon.
const HEAD_SHARE = 0.7
const BY_HAND_WORD_PX = 70
// What the word of who checked the rules has around it beyond a mark: its icon, its gap and its border.
const READ_PX = 18
/**
 * The narrowest face that draws marks: its head column holds the smallest head mark, a 24 px by-hand or read icon.
 * The 16 and 20 px pictures of a zone chip, a stack chip or a top card are pictures alone.
 */
const MARKS_MIN_PX = Math.ceil(24 / HEAD_SHARE)
// An icon of a mark with the gap after it.
const ICON_PX = 14
// The power/toughness or loyalty box at the bottom right, which lies at the bottom left once turned.
const STAT_BOX = { upright: 'right-[3%] bottom-[2.5%]', turned: 'bottom-[3%] left-[2.5%]' }

const MARK =
  'flex h-4 max-w-full items-center gap-0.5 rounded-sm px-1 font-semibold whitespace-nowrap shadow-sm'

const TONE: Record<ChipTone, string> = {
  plain: 'bg-foreground text-background',
  danger: 'bg-destructive text-background',
  quiet: 'bg-background/80 text-foreground ring-1 ring-foreground/50 ring-inset',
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
  const font = fontPx(text)
  const printed = usePrinted(object)
  if (width < MARKS_MIN_PX) return null
  const badge = statBadge(object, printed, statCounterOf(object))
  const manual = object.manual ?? []
  const granted = object.granted ?? []
  const chips = statusChips(object, role, links?.news)
  const damage = chips.find((chip) => chip.kind === 'damage')
  const sick = chips.some((chip) => chip.kind === 'sick')
  const head = chips.filter((chip) => ['role', 'identity', 'news'].includes(chip.kind))
  const kinds = counterChips(object)
  const host = links?.host
  const carried = links?.attaches ?? []
  const corner = CORNER[turned ? 'turned' : 'upright']
  const unattached = isUnattached(object)
  const paired = object.paired_with !== undefined
  const doors = links?.doors
  const protector = links?.protector
  const hasFoot =
    damage !== undefined ||
    kinds.length > 0 ||
    host !== undefined ||
    protector !== undefined ||
    carried.length > 0 ||
    unattached ||
    paired ||
    doors !== undefined ||
    revealed ||
    handNote !== undefined
  const footWidth = width * FOOT_SHARE
  const small = size === 'compact'
  // On a small upright face the stat box, drawn or printed, takes the corner the marks stand in, so they stand on it.
  const tight = badge !== null && width * FACE_SHARE - statWidth(badge.text) < LEAST_BESIDE_PX
  const first = counterMarks(kinds, { span: footWidth, rows: 1, fontPx: font, single: true })
  const above =
    hasFoot &&
    !turned &&
    (tight || (damage === undefined && counterBoxes(first, font).some(({ px }) => px > footWidth)))
  // A narrow face on its side has no room for the head column beside the stat box either, so it goes over the box.
  const headUp = turned && badge !== null && width * FACE_SHARE - statWidth(badge.text) < SIGN_PX
  // The head's signs share that one line with the foot stack.
  const states = head.length + (sick ? 1 : 0) + (manual.length > 0 ? 1 : 0)
  const height = turned ? (width * 5) / 7 : (width * 7) / 5
  const headHeight = turned ? height * FACE_SHARE : Math.max(height * HEAD_HEIGHT, HEAD_LEAST_PX)
  const headTall =
    (head.length + (sick ? 1 : 0) + granted.length + (note?.label === undefined ? 0 : 1)) * MARK_ROW_PX +
    (manual.length > 0 ? HEAD_MARK_PX + MARK_GAP_PX : 0)
  // Who checked its rules is the first to go where that line, or the column, is full.
  const unread = readWord(object) !== null
  const checked =
    unread &&
    (headUp
      ? (states + 1) * SIGN_PX - MARK_GAP_PX <= width * FACE_SHARE
      : headTall + HEAD_MARK_PX <= headHeight)
  const headSigns = states + (checked ? 1 : 0)
  const markRoom = above || turned ? width * FACE_SHARE - (headUp ? headSigns * SIGN_PX : 0) : footWidth
  // A word of the head column stops at the stat box, which shares the foot of a card on its side.
  const headRoom = Math.min(
    width * HEAD_SHARE,
    turned && !headUp && badge !== null ? width * FACE_SHARE - statWidth(badge.text) : Infinity,
  )
  // The word of what is new shares the one line of a low face with the signs beside it.
  const newsRoom = headUp ? width * FACE_SHARE - (headSigns - 1) * SIGN_PX : headRoom
  const wordFits = (word: string): boolean => !small && markPx(word, font) + ICON_PX <= markRoom
  const rows = footRows(height)
  const hand: MarkBox[] = [
    ...(revealed
      ? [{ px: small || footWidth < REVEALED_WORD_PX ? SIGN_PX : markPx('Revealed', font) + ICON_PX }]
      : []),
    ...(handNote === undefined
      ? []
      : [{ px: small || footWidth < NOTE_TEXT_PX ? SIGN_PX : markPx(noteLead(handNote), font) + ICON_PX }]),
  ]
  const linked =
    (host === undefined ? 0 : 1) +
    (protector === undefined ? 0 : 1) +
    (unattached ? 1 : 0) +
    (paired ? 1 : 0) +
    (doors === undefined ? 0 : 2)
  // The marks of an upright card have a row each, the first of them beside the stat box; a card on its side has one row
  // for all of them. A mark whose words are wider than its room is drawn as its sign, never cut.
  const marksWith = (inWords: boolean) => {
    const before = [
      ...hand,
      ...(damage === undefined
        ? []
        : [{ px: inWords ? markPx(damage.label, font) : signPx(statusGlyph(damage), font) }]),
    ]
    const counters = turned
      ? counterMarks(kinds, { span: markRoom, rows, fontPx: font, before })
      : counterMarks(kinds, {
          span: before.length > 0 ? width * FACE_SHARE : markRoom,
          rows: rows - before.length - linked - (rows > 2 && (links?.doing ?? []).length > 0 ? 1 : 0),
          fontPx: font,
          single: true,
        })
    const boxes = [...before, ...counterBoxes(counters, font)]
    return {
      counters,
      whole: turned ? rowsOf(boxes, markRoom) <= rows : (before.at(-1)?.px ?? 0) <= markRoom,
    }
  }
  const told = marksWith(true)
  const damageWords =
    told.whole && !(turned && told.counters.some((mark) => mark.more === true || mark.sign === true))
  const { counters, whole } = damageWords || damage === undefined ? told : marksWith(false)
  // The marks of the attachments get the lines of the foot stack that the damage, counters and links leave.
  const others = (damage === undefined ? 0 : 1) + counters.length + linked + hand.length
  const room = rows - others
  const written = carried.length > 0 && size !== 'compact' && room >= 2
  const { doings, attaches } = toldOnce(links?.doing ?? [], carried, written)
  // Beside the stat box of an upright card a mark would be cut, so without a foot stack to stand on it clears that line.
  const lifted = doings.length > 0 && !hasFoot && badge !== null && !turned
  const footLines = hasFoot
    ? Math.min(rows, others + (attaches.length > 0 ? 1 : 0)) + (above ? 1 : 0)
    : lifted
      ? 1
      : 0
  // Two lines at least, so the first mark can write its words whole; a card on its side has those over its stat box.
  const doingLines =
    turned && badge !== null
      ? Math.floor((height * FACE_SHARE - STAT_BOX_PX) / MARK_ROW_PX) - footLines
      : Math.max(2, Math.floor((height * STATE_HEIGHT) / MARK_ROW_PX) - footLines)
  // Beside a full column the top edge is free, unless the foot stack of a card on its side stands there.
  const columnPx = Math.max(
    manual.length > 0 ? HEAD_MARK_PX : SIGN_PX - MARK_GAP_PX,
    ...head.map((chip) => markPx(chip.label, font)).filter((px) => px <= headRoom),
  )
  const besidePx = width * (turned ? 0.025 : 0.03) + columnPx + MARK_GAP_PX
  const beside =
    unread &&
    !checked &&
    !headUp &&
    !(turned && (hasFoot || doings.length > 0)) &&
    besidePx + READ_SIGN_PX <= width
  const hasHead =
    head.length > 0 || granted.length > 0 || sick || manual.length > 0 || checked || note?.label !== undefined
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
              style={{ maxHeight: rows * MARK_ROW_PX - MARK_GAP_PX }}
              className={cn(
                'flex gap-0.5 overflow-hidden',
                corner.marks,
                above && '[&>*:first-child]:max-w-full',
                // Two signs keep one line, a few px over the edge rather than one of them left out.
                turned && !whole && others <= 2 && 'w-max max-w-none flex-nowrap',
              )}
            >
              {/* What the table put on the card comes first, so it is the line that stays at the foot. */}
              <HandMarks
                revealed={revealed}
                note={handNote}
                small={small}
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
                  title={statusGlyph(damage).words}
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
                  className={cn(MARK, 'shrink-0', COUNTER_TONE[mark.tone], text)}
                >
                  {mark.text}
                </span>
              ))}
              {host === undefined ? null : (
                <span
                  data-slot="card-attached-to"
                  title={`Attached to ${host}`}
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
                  <UserRoundCheck aria-hidden="true" className="size-3 shrink-0" />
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
                  title="Paired"
                  className={cn(MARK, 'border border-foreground bg-background text-foreground', text)}
                >
                  <LinkIcon aria-hidden="true" className="size-3 shrink-0" />
                  <span className={cn('truncate', !wordFits('Paired') && 'sr-only')}>Paired</span>
                </span>
              ) : null}
              {doors === undefined ? null : <DoorMarks doors={doors} compact={small} text={text} />}
              {unattached ? (
                <span
                  data-slot="card-unattached"
                  title="Unattached"
                  className={cn(
                    MARK,
                    'border border-dashed border-foreground bg-background text-foreground',
                    text,
                  )}
                >
                  <Unlink aria-hidden="true" className="size-3 shrink-0" />
                  <span className={cn('truncate', !wordFits('Unattached') && 'sr-only')}>Unattached</span>
                </span>
              ) : null}
            </span>
          ) : lifted ? (
            <span aria-hidden="true" className="h-5 shrink-0" />
          ) : null}
          <DoingMarks
            marks={doingMarks(doings, { lines: doingLines, span: width * FACE_SHARE, fontPx: font })}
            text={text}
          />
        </span>
      ) : null}
      {hasHead ? (
        <span
          data-slot="card-marks-head"
          style={{
            maxHeight: headUp ? MARK_ROW_PX - MARK_GAP_PX : headHeight,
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
            markPx(chip.label, font) <= headRoom ? (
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
                glyph={statusGlyph(chip, newsRoom, font)}
                slot="card-status"
                tone={chip.tone}
                className={cn('font-semibold shadow-sm', TONE[chip.tone], text)}
              />
            ),
          )}
          <ByHandMark
            object={object}
            spot="corner"
            compact={small || headRoom < BY_HAND_WORD_PX}
            text={text}
          />
          {checked ? (
            <ReadMark
              object={object}
              spot="corner"
              compact={small || headRoom < markPx(readWord(object) ?? '', font) + READ_PX}
              text={text}
            />
          ) : null}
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
      {beside ? (
        <span className={cn('absolute flex', turned ? 'top-[3%]' : 'top-[1.5%]')} style={{ right: besidePx }}>
          <ReadMark object={object} spot="chip" compact text={text} />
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
