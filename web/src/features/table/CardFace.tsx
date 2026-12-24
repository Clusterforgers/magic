import { Fragment, memo } from 'react'
import { CARD_CORNER } from '@/features/cards/CardImage'
import { useImageChoice } from '@/features/cards/imageSetting'
import { imageSizeFor, imageSourceOf, showsBack } from '@/features/cards/images'
import type { ImageSize } from '@/features/cards/images'
import { noteDrawnSize } from '@/features/cards/prefetch'
import { Link as LinkIcon, RotateCw, Unlink } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import {
  costNow,
  costPips,
  counterChips,
  foldCounters,
  counterLabels,
  frameOf,
  keywordLine,
  powerToughness,
  statCounterOf,
  statusChips,
  typeLine,
} from './cardModel'
import type { CombatRole, Frame, Links, StatusChip } from './cardModel'
import { FRAME, NARROW_PX, SIZE, TAP_MOTION } from './cardSize'
import { faceLines, wordRows, LEAST_SIGN_PX, LOW_FACE_PX, MARK_ROW_PX } from './faceRoom'
import type { CardSize } from './cardSize'
import { isUnattached } from '@/play/hosts'
import { BackFace, ImageFace, useDrawnWidth } from './ImageFace'
import { DoingMarks } from './DoingMarks'
import { DoorMarks } from './DoorMarks'
import { untold } from './attachMarks'
import { GrantMarks } from './GrantMarks'
import { NoteMark, RevealedMark } from './HandMarks'
import { ByHandMark } from './manual/ByHand'
import { clausesOf } from './manual/clauses'
import { ReadMark } from './manual/ReadMark'
import { ManaPips } from './ManaPips'
import { GlyphMark, counterGlyph, linkGlyph, noteGlyph, statusGlyph, turnedMarks } from './narrowMarks'
import { statBadge } from './overlay'
import { usePrinted } from './printed'
import { roomTitle } from './rooms'
import type { CardNote } from './prompt/marks'

interface CardFaceProps {
  object: ObjectView
  role: CombatRole | null
  size: CardSize
  /** The box comes from an enclosing row (`Card` `fit`); `size` then only picks which parts of the face are drawn. */
  fit?: boolean
  /** A compact face also draws the mana cost. */
  cost?: boolean
  /** Keep a tapped card upright, as the preview does: it says "tapped" in words instead. */
  upright?: boolean
  /** What the active prompt writes on the card, such as "At Ana"; drawn after the status labels. */
  note?: CardNote | undefined
  /** The face tops a pile of equal permanents: two edges peek out behind it. */
  stacked?: boolean
  /** What it is attached to and what is attached to it, by name: a cue beside the counters. */
  links?: Links | undefined
  /** The card is face up to every seat (`revealedPlace`): the "Revealed" mark. */
  revealed?: boolean
  /** The note a seat put on the card (`ObjectView.note`): the mark with its first words. */
  handNote?: string | undefined
  /** The picture size to ask for; the one the drawn width needs when left out. */
  imageSize?: ImageSize
}

/** The lines of name a face can spare: a face on its side is low, and a compact one has no type line (nor a cost, unless asked). */
function nameLinesOf(turned: boolean, full: boolean, size: CardSize, narrow: boolean): string {
  if (narrow) return 'line-clamp-1'
  if (turned) return size === 'compact' ? 'line-clamp-1' : 'line-clamp-2'
  return full ? 'line-clamp-2' : 'line-clamp-3'
}

// A name breaks between words, never inside one: a word wider than the face ends in an ellipsis.
function Words({ text, single }: { text: string; single: boolean }) {
  if (single) return <span className="block truncate">{text}</span>
  const words = text.split(/\s+/).filter((word) => word !== '')
  if (words.length < 2) return <span className="block truncate">{text}</span>
  return words.map((word, at) => (
    <Fragment key={at}>
      {at === 0 ? null : ' '}
      <span className="inline-block max-w-full truncate align-top">{word}</span>
    </Fragment>
  ))
}

// A token's frame keeps its colour on the border and takes the back's fill.
const TOKEN_BORDER: Record<Frame, string> = {
  white: 'border-border-strong',
  blue: 'border-mana-blue',
  black: 'border-mana-black',
  red: 'border-mana-red',
  green: 'border-mana-green',
  gold: 'border-mana-gold',
  colorless: 'border-mana-colorless',
}

// The edges stay inside the 6 px between boxes of a line and the 4 px between lines.
const PILE = 'shadow-[2px_2px_0_0_var(--color-border-strong),4px_4px_0_0_var(--color-border)]'

// What the art slot leaves of the face's width for a mark.
const ART_SHARE = 0.88
// A creature on its side lower than this (px) has 12 px left for its numbers.
const LOWEST_PX = 40
// The border, padding and margins of a face and its slot, left and right.
const SLOT_SIDES_PX = 20
// What a compact face draws beside its marks: its border, one line of name and its stat box.
const COMPACT_LINES_PX = 38
// A sign with its number and the gap after it.
const SIGN_PX = 30
const NAME_SIDES_PX = 14
// A mana symbol of the cost, which starts a second line when the first is full.
const PIP_PX = 18
// The height the name, cost, type line and stat box take from a face, and a row of chips with the gap under it.
const FACE_FRAME_PX = 70
const ART_ROW_PX = 20

/** The rows of the art slot of a face `height` px high that the marks of attachments may fill; the slot clips the rest. */
function artRoom(height: number, chips: number, links: Links | undefined): number {
  const rows = Math.floor((height - FACE_FRAME_PX) / ART_ROW_PX)
  return (
    rows -
    (chips > 0 ? 1 : 0) -
    (links?.host === undefined ? 0 : 1) -
    (links?.protector === undefined ? 0 : 1) -
    (links?.partner === undefined ? 0 : 1) -
    (links?.doors === undefined ? 0 : 2)
  )
}

/**
 * A card of the table: its picture with the state over it (`ImageFace`), the neutral back for a card the viewer may
 * not see, or the text face when pictures are off ("Card images": Text only) or the card has no picture source. The
 * text face stays under a picture while it loads and when it is missing.
 * Memoised: a prompt that marks or unmarks the card redraws the button around the face, not the face.
 */
export const CardFace = memo(function CardFace(props: CardFaceProps) {
  const { object, size, fit = false, upright = false, stacked = false } = props
  const choice = useImageChoice()
  const width = useDrawnWidth(size, fit)
  if (choice === 'text') return <TextFace {...props} />
  const turned = object.permanent?.tapped === true && !upright
  const box = fit ? null : SIZE[size].vars
  if (showsBack(object))
    return (
      <BackFace
        box={box}
        turned={turned}
        label={object.face_down === true ? 'Face-down card' : 'Hidden card'}
        object={object}
        role={props.role}
        size={size}
        note={props.note}
        links={props.links}
        revealed={props.revealed}
        handNote={props.handNote}
      />
    )
  const source = imageSourceOf(object)
  if (source === null) return <TextFace {...props} />
  const picture = props.imageSize ?? imageSizeFor(width)
  // A size the table draws by width is one a prefetch loads (`prefetch.ts`); a preview names its own.
  if (props.imageSize === undefined) noteDrawnSize(picture)
  return (
    <ImageFace
      source={source}
      box={box}
      turned={turned}
      stacked={stacked}
      imageSize={picture}
      object={object}
      role={props.role}
      size={size}
      note={props.note}
      links={props.links}
      revealed={props.revealed}
      handNote={props.handNote}
    >
      {(status) => (
        <TextFace {...props} stacked={false} card={status === 'failed' && source.kind === 'token'} />
      )}
    </ImageFace>
  )
})

const PLATE = 'rounded-sm border border-foreground/30 bg-background/80'
// A text face is plain, or drawn as a card where a token's picture is missing: a rounded frame in the card's colour,
// plates for the name and the type line, a rules box and a boxed power/toughness.
const PARTS = {
  plain: {
    body: 'rounded-md border-2',
    name: 'px-1 pt-0.5',
    type: 'px-1 text-foreground/85',
    rules: 'px-1',
    stat: 'self-end rounded-tl-md bg-foreground px-1.5 text-background',
  },
  card: {
    body: `${CARD_CORNER} border-[3px]`,
    name: `mx-0.5 mt-0.5 px-1 ${PLATE}`,
    type: `mx-0.5 px-1 ${PLATE}`,
    rules: `mx-0.5 mb-0.5 px-1 py-px ${PLATE} bg-background/90`,
    stat: 'mr-0.5 mb-0.5 self-end rounded-md border-2 border-foreground/70 bg-background px-1.5 text-foreground',
  },
}

interface TurnedMarksProps {
  chips: readonly StatusChip[]
  /** The stat box's number, drawn invisible to keep its room; none when the face has no stat box. */
  statText: string | number | null
  statClass: string
  /** The slot's own marks are words, which need a higher row before they give way to these signs. */
  words: boolean
}

/**
 * The stat row of a compact turned face whose art slot holds no row of marks: the most important marks as 12 px
 * glyphs left of the stat box, as many as fit whole. A child of the art slot, so its container query shows the row
 * exactly where the slot hides its own marks; positioned on the face, so the slot does not clip it. Drawn for the eye
 * only: the card's name says the same words.
 */
function TurnedMarks({ chips, statText, statClass, words }: TurnedMarksProps) {
  const marks = turnedMarks(chips)
  if (marks.length === 0) return null
  return (
    <span
      data-turned-marks
      aria-hidden="true"
      className={cn(
        'absolute inset-x-0 bottom-0.5 hidden items-center',
        words
          ? chips.length > 1
            ? '[@container(max-height:36px)]:flex'
            : '[@container(max-height:16px)]:flex'
          : '[@container(max-height:11.5px)]:flex',
      )}
    >
      {/* A first item of no width: a glyph wider than the room wraps onto the hidden second line, never cut. */}
      <span className="flex h-3 min-w-0 flex-1 flex-wrap overflow-hidden pl-px">
        <span className="h-3 w-0" />
        {marks.map((chip) => (
          <GlyphMark
            key={chip.label}
            glyph={statusGlyph(chip)}
            slot="card-turned-mark"
            tone={chip.tone}
            quiet
            className={cn(
              'ml-0.5 h-3 px-px text-xs font-medium text-background',
              chip.tone === 'danger' ? 'bg-destructive' : 'bg-foreground',
            )}
          />
        ))}
      </span>
      {/* The stat box's room: its number drawn invisible, as generated content so the card's text holds it once. */}
      {statText === null ? null : (
        <span data-stat={statText} className={cn(statClass, 'invisible before:content-[attr(data-stat)]')} />
      )}
    </span>
  )
}

interface TextFaceProps extends CardFaceProps {
  /** Draw it as a card: the face of a token whose picture the server has none of. */
  card?: boolean
}

/**
 * What a card looks like as text: name, cost, a place for art, type line and power/toughness, in its colour. Plain
 * `span`s so it can sit inside a button. A tapped card lies on its side inside the box of an upright one: a landscape
 * face as wide as the box and five sevenths as high, its text upright and as large as ever, plus the word "Tapped"
 * (never colour alone). A row therefore counts one box for it, tapped or not.
 */
export function TextFace({
  object,
  role,
  size,
  fit = false,
  cost = false,
  upright = false,
  note,
  stacked = false,
  links,
  revealed = false,
  handNote,
  card = false,
}: TextFaceProps) {
  const classes = SIZE[size]
  const width = useDrawnWidth(size, fit)
  const parts = PARTS[card ? 'card' : 'plain']
  const turned = object.permanent?.tapped === true && !upright
  const frame = frameOf(object)
  const full = size !== 'compact' && !turned
  const chips = statusChips(object, role)
  const keywords = keywordLine(object)
  const pt = powerToughness(object)
  const counters = counterLabels(object)
  const stat = statCounterOf(object)
  const modified = statBadge(object, usePrinted(object), stat)?.modified ?? null
  // A compact face that draws its cost keeps two lines of name, so the name and the cost fit the top a hand row shows.
  const narrow = size === 'compact' && width < NARROW_PX
  const shownCost = costNow(object)
  const height = turned ? (width * 5) / 7 : (width * 7) / 5
  // A token whose picture is missing still looks like a card: the card back's colours, its name, "Token" and its type.
  const token = object.kind === 'Token'
  // Only a token drawn as text is dark; one drawn as a card (its picture is missing) keeps its frame colour.
  const dark = token && !card
  const statText = pt ?? stat?.count ?? null
  const shortTurned = turned && (size === 'compact' || height < LOW_FACE_PX)
  const marked = full && clausesOf(object).length > 0
  // What the card is doing now needs the room more than a second line of its type or keywords.
  const hasMarks =
    chips.length > 0 ||
    counters.length > 0 ||
    (links?.doing ?? []).length > 0 ||
    (links?.attaches ?? []).length > 0 ||
    links?.host !== undefined ||
    links?.protector !== undefined ||
    object.paired_with !== undefined ||
    isUnattached(object) ||
    revealed ||
    handNote !== undefined
  const words = [
    ...chips.map((chip) => chip.label),
    ...counters,
    ...(links?.host === undefined ? [] : [`On ${links.host}`]),
    ...(links?.protector === undefined ? [] : [`Protected by ${links.protector}`]),
  ]
  // Two lines for one mark of `doing.ts`, which writes its words whole.
  const doingRows = (links?.doing ?? []).length > 0 ? 2 : 0
  const wordLines = wordRows(words, width - SLOT_SIDES_PX)
  const pips = full && shownCost !== null ? costPips(shownCost).length : 0
  const lines = faceLines({
    height,
    cost: Math.ceil((pips * PIP_PX) / (width - NAME_SIDES_PX)),
    keywords: keywords !== null,
    marks: Math.max(hasMarks ? 1 : 0, wordLines + doingRows + ((links?.attaches ?? []).length > 0 ? 1 : 0)),
  })
  const nameLines =
    full && lines.name === 1
      ? 'line-clamp-1'
      : nameLinesOf(turned, full || (cost && shownCost !== null), size, narrow)
  const typeLines = lines.type < 2 ? 'line-clamp-1' : 'line-clamp-2'
  // One row of a small face holds signs, not words: each says its words in a tooltip and the card's spoken name.
  // The counters that fit as signs, those that matter most first, and how many kinds are left out.
  const folded = foldCounters(
    counterChips(object),
    Math.max(1, full ? lines.rows : Math.floor((height - COMPACT_LINES_PX) / MARK_ROW_PX)) *
      Math.max(1, Math.floor((width - SLOT_SIDES_PX) / SIGN_PX)) -
      chips.length,
  )
  const signs = narrow || (full && !shortTurned && wordLines > Math.max(1, lines.rows - doingRows))
  // A compact turned face pads its stat box less, so a 50 px creature keeps room for one mark beside it.
  const statClass = cn(
    classes.name,
    parts.stat,
    'leading-snug font-bold tabular-nums',
    shortTurned && 'px-1',
    // The lowest faces hold the name and the numbers only with nothing to spare.
    turned && height < LOWEST_PX && 'shrink-0 pt-px leading-none',
  )
  return (
    <span
      data-slot="card-face"
      data-frame={frame}
      data-turned={turned || undefined}
      data-card-like={card || undefined}
      className={cn(
        'relative flex w-(--card-w) flex-col overflow-hidden text-left text-card-foreground ring-1 ring-foreground/15',
        parts.body,
        stacked ? PILE : 'shadow-[0_2px_6px_oklch(0_0_0/0.45)]',
        turned ? 'h-[calc(var(--card-w)*5/7)]' : 'h-(--card-h)',
        TAP_MOTION,
        fit ? null : classes.vars,
        dark ? cn(TOKEN_BORDER[frame], 'bg-card-back text-white') : FRAME[frame],
      )}
    >
      <span className={cn(classes.name, parts.name, 'leading-tight font-semibold')}>
        <span data-name className={cn('block', nameLines)}>
          <Words text={roomTitle(object.name, links?.doors)} single={narrow} />
        </span>
      </span>
      {(full || (cost && !turned)) && shownCost !== null ? (
        <ManaPips
          pips={costPips(shownCost)}
          sizeClass={classes.pip}
          label={object.cost_now === undefined ? 'Mana cost' : 'Mana cost now'}
          className="px-1 pt-0.5"
        />
      ) : null}
      {/* The place for card art: fill this slot when ObjectView carries an image id. */}
      <span
        data-slot="card-art"
        className={cn(
          'mx-1 my-0.5 flex min-h-0 flex-1 flex-wrap content-start gap-0.5 overflow-hidden rounded-sm p-0.5',
          // A compact turned face has a few px of art: its marks are 12 px high, and where even that row does not fit
          // they drop out rather than show cut in half; the most important move beside the stat box (`turnedMarks`).
          shortTurned && 'my-0 p-0 [container-type:size]',
          shortTurned &&
            (size === 'compact'
              ? '[&>[data-glyph]]:h-3 [&>:not([data-turned-marks])]:[@container(max-height:11.5px)]:hidden'
              : chips.length > 1
                ? '[&>:not([data-turned-marks])]:[@container(max-height:36px)]:hidden'
                : '[&>:not([data-turned-marks])]:[@container(max-height:16px)]:hidden'),
          // Glyph marks (`narrowMarks`) that never shrink: a word cut to a stub would not read.
          signs && 'items-start *:shrink-0',
          dark ? 'bg-black/25' : 'bg-foreground/5',
        )}
      >
        {chips.map((chip) => {
          const { label, tone } = chip
          const back = tone === 'danger' ? 'bg-destructive' : 'bg-foreground'
          if (signs)
            return (
              <GlyphMark
                key={label}
                glyph={statusGlyph(chip)}
                slot="card-status"
                tone={tone}
                className={cn('font-medium text-background', back, classes.text)}
              />
            )
          const compactIcon = size === 'compact' && label === 'Tapped'
          return (
            <span
              key={label}
              data-slot="card-status"
              data-tone={tone}
              className={cn(
                'h-fit rounded-sm px-1 leading-snug font-medium text-background',
                back,
                classes.text,
                // A compact tapped land is too narrow for the word: an icon, the word kept for screen readers.
                compactIcon && 'inline-flex items-center px-0.5 py-px leading-none',
              )}
            >
              {compactIcon ? <RotateCw aria-hidden="true" className="size-2.5 shrink-0" /> : null}
              <span className={cn(compactIcon && 'sr-only')}>{label}</span>
            </span>
          )
        })}
        <DoingMarks
          doings={links?.doing ?? []}
          lines={
            shortTurned ? 1 : narrow ? 2 : Math.max(1, Math.min(3, lines.rows - (words.length > 0 ? 1 : 0)))
          }
          span={width * ART_SHARE}
          text={classes.text}
        />
        {signs
          ? folded.shown.map((chip) => (
              <GlyphMark
                key={`counter-${chip.key}`}
                glyph={counterGlyph(chip)}
                slot="card-counter"
                className={cn(
                  'border border-foreground bg-background font-semibold text-foreground',
                  classes.text,
                )}
              />
            ))
          : counters.map((label) => (
              <span
                key={`counter-${label}`}
                data-slot="card-counter"
                className={cn(
                  'h-fit rounded-sm border border-foreground bg-background px-1 leading-snug font-semibold text-foreground',
                  classes.text,
                )}
              >
                {label}
              </span>
            ))}
        {signs && folded.rest.length > 0 ? (
          <span
            data-slot="card-counters-more"
            title={folded.rest.map((chip) => counterGlyph(chip).words).join(', ')}
            className={cn('leading-4 font-semibold', classes.text)}
          >
            +{folded.rest.length}
          </span>
        ) : null}
        {links?.host === undefined ? null : signs ? (
          <GlyphMark
            glyph={linkGlyph('host', links.host)}
            slot="card-attached-to"
            className={cn(
              'border border-dashed border-foreground bg-background text-foreground',
              classes.text,
            )}
          />
        ) : (
          <span
            data-slot="card-attached-to"
            className={cn(
              'h-fit max-w-full rounded-sm border border-dashed border-foreground bg-background px-1 leading-snug break-words text-foreground',
              classes.text,
            )}
          >
            On {links.host}
          </span>
        )}
        {links?.protector === undefined ? null : signs ? (
          <GlyphMark
            glyph={linkGlyph('protector', links.protector)}
            slot="card-protector"
            className={cn('border border-foreground bg-background text-foreground', classes.text)}
          />
        ) : (
          <span
            data-slot="card-protector"
            className={cn(
              'h-fit max-w-full rounded-sm border border-foreground bg-background px-1 leading-snug break-words text-foreground',
              classes.text,
            )}
          >
            Protected by {links.protector}
          </span>
        )}
        <GrantMarks
          attaches={untold(links?.attaches ?? [], {
            owner: (links?.doing ?? []).some((one) => one.kind === 'owner'),
            restrictions: false,
          })}
          compact={size === 'compact'}
          room={artRoom(turned ? (width * 5) / 7 : (width * 7) / 5, chips.length + counters.length, links)}
          span={width * ART_SHARE}
          text={classes.text}
        />
        {links?.doors === undefined ? null : (
          <DoorMarks doors={links.doors} compact={size === 'compact'} text={classes.text} spot="art" />
        )}
        {object.paired_with === undefined ? null : (
          <span
            data-slot="card-paired"
            className={cn(
              'inline-flex h-fit max-w-full items-center gap-0.5 rounded-sm border border-foreground bg-background px-1 leading-snug text-foreground',
              classes.text,
            )}
          >
            <LinkIcon aria-hidden="true" className="size-3 shrink-0" />
            <span className={cn(size === 'compact' && 'sr-only')}>Paired</span>
          </span>
        )}
        {isUnattached(object) ? (
          <span
            data-slot="card-unattached"
            className={cn(
              'inline-flex h-fit max-w-full items-center gap-0.5 rounded-sm border border-dashed border-foreground bg-background px-1 leading-snug text-foreground',
              classes.text,
            )}
          >
            <Unlink aria-hidden="true" className="size-3 shrink-0" />
            <span className={cn(size === 'compact' && 'sr-only')}>Unattached</span>
          </span>
        ) : null}
        {revealed ? <RevealedMark compact={size === 'compact'} text={classes.text} /> : null}
        {handNote === undefined ? null : (
          <NoteMark note={handNote} compact={size === 'compact'} text={classes.text} />
        )}
        {/* What the card is doing comes before who has checked it, so this mark is the one without room. */}
        <ReadMark object={object} spot="chip" compact={size === 'compact' || signs} text={classes.text} />
        {shortTurned && height >= LEAST_SIGN_PX ? (
          <TurnedMarks chips={chips} statText={statText} statClass={statClass} words={size !== 'compact'} />
        ) : null}
      </span>
      {/* In a corner: a chip in the art lies on the middle of the face, and a press there is the card's. */}
      <ByHandMark object={object} spot="foot" compact={!full} text={classes.text} />
      {/* A corner badge: the art slot shrinks to nothing on a small card, which would hide the label. */}
      {note?.label === undefined ? null : narrow ? (
        <GlyphMark
          glyph={noteGlyph(note.label)}
          slot="card-note"
          className={cn(
            'absolute top-0.5 right-0.5 z-10 in-data-[highlight=selected]:right-4.5 bg-primary font-medium text-primary-foreground shadow-sm',
            classes.text,
          )}
        />
      ) : (
        <span
          data-slot="card-note"
          className={cn(
            'absolute top-0.5 right-0.5 z-10 in-data-[highlight=selected]:right-4.5 max-w-[80%] truncate rounded-sm bg-primary px-1 leading-snug font-medium text-primary-foreground shadow-sm',
            classes.text,
          )}
        >
          {size === 'compact' ? note.label.replace(/^Pay /, '') : note.label}
        </span>
      )}
      {full && lines.type > 0 ? (
        <span
          data-slot="card-type-line"
          className={cn(classes.text, parts.type, typeLines, 'leading-tight', dark && 'text-white/85')}
        >
          {token ? `Token ${typeLine(object)}` : typeLine(object)}
        </span>
      ) : null}
      {full && keywords !== null && lines.keywords > 0 ? (
        <span
          data-slot="card-keywords"
          className={cn(
            classes.text,
            parts.rules,
            lines.keywords < 2 ? 'line-clamp-1' : 'line-clamp-2',
            'leading-tight',
          )}
        >
          {keywords}
        </span>
      ) : null}
      {pt === null && stat === null ? (
        // The mana strip lies over the bottom left of the face, so the type line moves up clear of it.
        <span
          data-slot="card-foot"
          className={cn(
            'h-1 shrink-0 group-has-[[data-slot=mana-strip]]/card:h-5',
            // The by-hand mark stands in the bottom left corner: the type line ends above it.
            marked && 'h-7 group-has-[[data-slot=mana-strip]]/card:h-12',
            // Two px more for the marks row of a compact turned face, so a tapped land's mark fits whole.
            turned && size === 'compact' && 'h-0.5',
          )}
        />
      ) : (
        <span
          data-slot={pt === null && stat !== null ? `card-${stat.kind}` : 'card-pt'}
          data-modified={modified ?? undefined}
          className={cn(
            statClass,
            // The lowest face has no line of its own for the numbers: they lie over its corner instead of being cut.
            turned && height < LOWEST_PX && 'absolute right-0 bottom-0',
            // The by-hand mark beside the box is taller than a short one: the lines above end clear of it.
            marked && 'mt-1.5',
            modified === 'up' && 'border-background bg-support-verified text-background',
            modified === 'down' && 'border-background bg-destructive text-background',
          )}
        >
          {pt ?? stat?.count}
        </span>
      )}
    </span>
  )
}
