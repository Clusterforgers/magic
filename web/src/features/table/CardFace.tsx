import { Fragment, memo } from 'react'
import { CARD_CORNER } from '@/features/cards/CardImage'
import { useImageChoice } from '@/features/cards/imageSetting'
import { imageSizeFor, imageSourceOf, showsBack } from '@/features/cards/images'
import type { ImageSize } from '@/features/cards/images'
import { noteDrawnSize } from '@/features/cards/prefetch'
import { Link as LinkIcon, Unlink } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import {
  pricePips,
  counterChips,
  frameOf,
  keywordLine,
  powerToughness,
  statCounterOf,
  statusChips,
  typeLine,
} from './cardModel'
import type { ChipTone, CombatRole, Frame, Links, StatusChip } from './cardModel'
import { FRAME, NARROW_PX, SIZE, TAP_MOTION } from './cardSize'
import { faceMarks } from './faceMarks'
import type { LaterMark } from './faceMarks'
import { LEAST_SIGN_PX, LOW_FACE_PX, LOWEST_FACE_PX, rowsOf, statWidth } from './faceRoom'
import type { CardSize } from './cardSize'
import { isUnattached } from '@/play/hosts'
import { BackFace, ImageFace, useDrawnWidth } from './ImageFace'
import { DoingMarks } from './DoingMarks'
import { DoorMarks } from './DoorMarks'
import { fontPx, GrantMarks } from './GrantMarks'
import { glyphPx } from './markLayout'
import { NoteMark, RevealedMark } from './HandMarks'
import { ByHandMark } from './manual/ByHand'
import { clausesOf } from './manual/clauses'
import { ReadMark, readWord } from './manual/ReadMark'
import { ManaPips } from './ManaPips'
import { GlyphMark, linkGlyph, lowMarks, noteGlyph, statusGlyph, turnedMarks } from './narrowMarks'
import { statBadge } from './overlay'
import { usePrinted } from './printed'
import { noteLead } from './revealed'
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
function nameLinesOf(turned: boolean, full: boolean, size: CardSize): string {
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

// What the borders of a face, and the margins and padding of its slot, take from the width of a row of marks.
const SLOT_SIDES_PX = { plain: 8, card: 10 }
// The by-hand mark of a low face with its gap.
const BY_HAND_PX = 18
// What the borders of a face and the padding of its name take from the width of a line of its name or its cost.
const NAME_SIDES_PX = { plain: 14, card: 20, narrow: 8 }
// What the plates of a token drawn as a card add to its height, and the one of its rules.
const PLATES_PX = 12
const RULES_PLATE_PX = 6
// A mana symbol of the cost with its gap, which starts a second line when the first is full.
const PIP_PX = 18
// The px of a name's letters by size.
const NAME_PX: Record<CardSize, number> = { compact: 12, normal: 12, medium: 14, large: 16 }
// The foot of a card without a number, with the mana strip of a land over it, and what the by-hand mark adds to each.
const FOOT_PX = { bare: 4, land: 20, marked: 28, markedLand: 48, markedStat: 6 }

/** The px of the foot of a face beside its number. */
function footOf(object: ObjectView, stat: boolean, marked: boolean): number {
  if (stat) return marked ? FOOT_PX.markedStat : 0
  const land = object.types.includes('Land')
  return marked ? (land ? FOOT_PX.markedLand : FOOT_PX.marked) : land ? FOOT_PX.land : FOOT_PX.bare
}

/** How many lines a name takes at `namePx`: it breaks between words. */
function nameRows(title: string, namePx: number, span: number): number {
  const words = title.split(/\s+/).map((word) => ({ px: Math.min(span, (glyphPx(word) * namePx) / 11 + 1) }))
  return Math.max(1, Math.min(2, rowsOf(words, span)))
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
  /** The row that hides these marks where it stands whole is 12 px high, not 16. */
  small: boolean
  /** The by-hand mark stands in the corner before them. */
  after: boolean
}

/**
 * The stat row of a low turned face whose art slot holds no row of marks: the most important marks as 12 px
 * glyphs left of the stat box, as many as fit whole. A child of the art slot, so its container query shows the row
 * exactly where the slot hides its own marks; positioned on the face, so the slot does not clip it. Drawn for the eye
 * only: the card's name says the same words.
 */
function TurnedMarks({ chips, statText, statClass, small, after }: TurnedMarksProps) {
  const marks = turnedMarks(chips)
  if (marks.length === 0) return null
  return (
    <span
      data-turned-marks
      aria-hidden="true"
      className={cn(
        'absolute right-0 bottom-0.5 hidden items-center',
        after ? 'left-5' : 'left-0',
        small ? '[@container(max-height:11.5px)]:flex' : '[@container(max-height:15.5px)]:flex',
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

/** What the card hangs on or who protects it, in whole words over one or two lines. */
function LinkMark({
  slot,
  lines,
  dashed = false,
  text,
}: {
  slot: string
  lines: readonly string[]
  dashed?: boolean
  text: string
}) {
  return (
    <span
      data-slot={slot}
      className={cn(
        'h-fit max-w-full rounded-sm bg-background px-1 whitespace-nowrap text-foreground outline-1 -outline-offset-1 outline-foreground',
        dashed ? 'outline-dashed' : 'outline-solid',
        text,
      )}
    >
      {lines.map((line, at) => (
        <Fragment key={line}>
          {at === 0 ? null : ' '}
          <span className="block truncate">{line}</span>
        </Fragment>
      ))}
    </span>
  )
}

const CHIP_LOOK: Record<ChipTone, string> = {
  plain: 'bg-foreground text-background',
  danger: 'bg-destructive text-background',
  quiet: 'bg-background/70 text-foreground ring-1 ring-foreground/50 ring-inset',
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
  const chips = statusChips(object, role, links?.news)
  const keywords = keywordLine(object)
  const pt = powerToughness(object)
  const stat = statCounterOf(object)
  const modified = statBadge(object, usePrinted(object), stat)?.modified ?? null
  // A compact face that draws its cost keeps two lines of name, so the name and the cost fit the top a hand row shows.
  const narrow = size === 'compact' && width < NARROW_PX
  const shownCost = pricePips(object)
  const height = turned ? (width * 5) / 7 : (width * 7) / 5
  // A token whose picture is missing still looks like a card: the card back's colours, its name, "Token" and its type.
  const token = object.kind === 'Token'
  // Only a token drawn as text is dark; one drawn as a card (its picture is missing) keeps its frame colour.
  const dark = token && !card
  const statText = pt ?? stat?.count ?? null
  const low = turned && (size === 'compact' || height < LOW_FACE_PX)
  const marked = full && clausesOf(object).length > 0
  const title = roomTitle(object.name, links?.doors)
  const priced = (full || (cost && !turned)) && shownCost !== null
  const drawnAs = card ? 'card' : 'plain'
  // Over the corner of the lowest face its number takes from the one row of marks, and so does the by-hand mark.
  const number = turned && height < LOWEST_FACE_PX && statText !== null
  const taken = number ? statWidth(String(statText)) - (card ? 4 : 10) : 0
  const hand = number && clausesOf(object).length > 0 ? BY_HAND_PX : 0
  const span = Math.max(0, width - SLOT_SIDES_PX[drawnAs] - taken - hand)
  const nameSides = NAME_SIDES_PX[card && narrow ? 'narrow' : drawnAs]
  const rows = nameRows(title, NAME_PX[size], width - nameSides)
  // A narrow token of a short name says what it is in the free second line: "Goblin", "Token" beside "Goblin", "Piker".
  const kindLine = token && narrow && !turned && rows === 1
  const drawn = faceMarks(
    {
      chips: number ? lowMarks(chips) : chips,
      doings: links?.doing ?? [],
      counters: counterChips(object),
      host: links?.host,
      protector: links?.protector,
      attaches: links?.attaches ?? [],
      doors: links?.doors,
      paired: object.paired_with !== undefined,
      unattached: isUnattached(object),
      revealed,
      note: handNote === undefined ? undefined : noteLead(handNote),
      read: readWord(object) ?? undefined,
    },
    {
      parts: {
        height,
        namePx: NAME_PX[size],
        nameLines: turned && size === 'compact' ? 1 : kindLine ? 2 : rows,
        costLines: priced
          ? rowsOf(
              shownCost.map(() => ({ px: PIP_PX - 2 })),
              width - nameSides,
            )
          : 0,
        pays: object.permanent === null,
        type: full,
        keywords: full && keywords !== null,
        foot:
          footOf(object, statText !== null, marked) +
          (card ? PLATES_PX + (full && keywords !== null ? RULES_PLATE_PX : 0) : 0),
        stat: statText !== null,
        low,
      },
      span,
      fontPx: fontPx(classes.text),
      narrow,
    },
  )
  const later = (mark: LaterMark): boolean => drawn.later.has(mark)
  const signed = (mark: LaterMark): boolean => drawn.later.get(mark) === 'sign'
  // A narrow face writes a second line of its name where its marks leave the room: names that begin alike differ there.
  const single = narrow && (turned || drawn.name === 1)
  const nameLines =
    single || (drawn.name === 1 && size !== 'compact')
      ? 'line-clamp-1'
      : nameLinesOf(turned, narrow || full || (cost && shownCost !== null), size)
  // A compact turned face pads its stat box less, so a 50 px creature keeps room for one mark beside it.
  const statClass = cn(
    classes.name,
    parts.stat,
    'leading-snug font-bold tabular-nums',
    low && 'px-1',
    // The lowest faces hold the name and the numbers only with nothing to spare.
    turned && height < LOWEST_FACE_PX && 'shrink-0 pt-px leading-none',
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
        turned ? 'h-[calc(var(--card-w)*5/7)] self-start' : 'h-(--card-h)',
        TAP_MOTION,
        fit ? null : classes.vars,
        dark ? cn(TOKEN_BORDER[frame], 'bg-card-back text-white') : FRAME[frame],
      )}
    >
      {/* The name plate of a narrow token gives its margins to the name. */}
      <span
        className={cn(
          classes.name,
          parts.name,
          card && narrow && 'mx-0 border-0 px-px',
          'leading-tight font-semibold',
        )}
      >
        <span data-name className={cn('block', nameLines)}>
          <Words text={title} single={single} />
        </span>
        {kindLine && drawn.name === 2 ? (
          <span data-slot="token-line" className="block truncate font-normal opacity-80">
            Token
          </span>
        ) : null}
      </span>
      {/* Between two parts of the face, so what is read off it says "Hill Giant 3/3" as the card's name does. */}{' '}
      {priced && drawn.cost ? (
        <ManaPips
          pips={shownCost}
          sizeClass={classes.pip}
          label={object.cost_now === undefined ? 'Mana cost' : 'Mana cost now'}
          className="px-1 pt-0.5"
        />
      ) : null}
      {/* The place for card art: fill this slot when ObjectView carries an image id. */}
      <span
        data-slot="card-art"
        className={cn(
          'mx-px my-px flex min-h-0 flex-1 flex-wrap content-start gap-0.5 overflow-hidden rounded-sm p-px',
          // A low turned face has a few px of art: where not even one row fits, its marks drop out rather than show cut
          // in half, and the most important move beside the stat box (`TurnedMarks`).
          low && 'my-0 py-0 [container-type:size]',
          hand > 0 && 'ps-4.5',
          low &&
            (size === 'compact'
              ? '[&>[data-slot]]:h-3 [&>[data-slot]]:leading-3 [&>:not([data-turned-marks])]:[@container(max-height:11.5px)]:hidden'
              : '[&>:not([data-turned-marks])]:[@container(max-height:15.5px)]:hidden'),
          // Signs never shrink: one cut to a stub would not read.
          'items-start [&>[data-glyph]]:shrink-0',
          dark ? 'bg-black/25' : 'bg-foreground/5',
        )}
      >
        {drawn.chips.map(({ chip, sign }) => {
          const { label, tone } = chip
          const back = CHIP_LOOK[tone]
          if (sign)
            return (
              <GlyphMark
                key={label}
                glyph={statusGlyph(chip)}
                slot="card-status"
                tone={tone}
                className={cn('font-medium', back, classes.text)}
              />
            )
          return (
            <span
              key={label}
              data-slot="card-status"
              data-tone={tone}
              className={cn('h-4 rounded-sm px-1 font-medium whitespace-nowrap', back, classes.text)}
            >
              {label}
            </span>
          )
        })}
        <DoingMarks marks={drawn.doings} text={classes.text} />
        {drawn.counters.map((mark) => (
          <span
            key={`counter-${mark.key}`}
            data-slot={mark.more === true ? 'card-counters-more' : 'card-counter'}
            title={mark.words}
            className={cn(
              'h-4 rounded-sm bg-background px-1 font-semibold whitespace-nowrap text-foreground ring-1 ring-foreground ring-inset',
              classes.text,
            )}
          >
            {mark.text}
          </span>
        ))}
        {links?.host === undefined || !later('host') ? null : signed('host') ? (
          <GlyphMark
            glyph={linkGlyph('host', links.host)}
            slot="card-attached-to"
            className={cn(
              'border border-dashed border-foreground bg-background text-foreground',
              classes.text,
            )}
          />
        ) : (
          <LinkMark slot="card-attached-to" lines={drawn.hostLines} dashed text={classes.text} />
        )}
        {links?.protector === undefined || !later('protector') ? null : signed('protector') ? (
          <GlyphMark
            glyph={linkGlyph('protector', links.protector)}
            slot="card-protector"
            className={cn('border border-foreground bg-background text-foreground', classes.text)}
          />
        ) : (
          <LinkMark slot="card-protector" lines={drawn.protectorLines} text={classes.text} />
        )}
        {later('grants') ? (
          <GrantMarks
            attaches={drawn.attaches}
            compact={signed('grants')}
            room={drawn.grantRows}
            span={span}
            text={classes.text}
          />
        ) : null}
        {links?.doors === undefined || !later('doors') ? null : (
          <DoorMarks doors={links.doors} compact={signed('doors')} text={classes.text} />
        )}
        {later('paired') ? (
          <span
            data-slot="card-paired"
            className={cn(
              'inline-flex h-4 max-w-full items-center gap-0.5 rounded-sm border border-foreground bg-background px-1 text-foreground',
              classes.text,
            )}
          >
            <LinkIcon aria-hidden="true" className="size-3 shrink-0" />
            <span className={cn(signed('paired') && 'sr-only')}>Paired</span>
          </span>
        ) : null}
        {later('unattached') ? (
          <span
            data-slot="card-unattached"
            className={cn(
              'inline-flex h-4 max-w-full items-center gap-0.5 rounded-sm border border-dashed border-foreground bg-background px-1 text-foreground',
              classes.text,
            )}
          >
            <Unlink aria-hidden="true" className="size-3 shrink-0" />
            <span className={cn(signed('unattached') && 'sr-only')}>Unattached</span>
          </span>
        ) : null}
        {later('revealed') ? <RevealedMark compact={signed('revealed')} text={classes.text} /> : null}
        {handNote === undefined || !later('note') ? null : (
          <NoteMark note={handNote} compact={signed('note')} text={classes.text} />
        )}
        {/* What the card is doing comes before who has checked it, so this mark is the one without room. */}
        {later('read') ? (
          <ReadMark object={object} spot="chip" compact={signed('read')} text={classes.text} />
        ) : null}
        {low && height >= LEAST_SIGN_PX ? (
          <TurnedMarks
            chips={chips}
            statText={statText}
            statClass={statClass}
            small={size === 'compact'}
            after={clausesOf(object).length > 0}
          />
        ) : null}
      </span>
      {/* In a corner: a chip in the art lies on the middle of the face, and a press there is the card's. */}
      <ByHandMark object={object} spot="foot" compact={!full} low={turned} text={classes.text} />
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
      )}{' '}
      {full && drawn.type > 0 ? (
        <span
          data-slot="card-type-line"
          className={cn(
            classes.text,
            parts.type,
            drawn.type === 1 ? 'line-clamp-1' : 'line-clamp-2',
            'leading-tight',
            dark && 'text-white/85',
          )}
        >
          {token ? `Token ${typeLine(object)}` : typeLine(object)}
        </span>
      ) : null}{' '}
      {full && keywords !== null && drawn.keywords > 0 ? (
        <span
          data-slot="card-keywords"
          className={cn(
            classes.text,
            parts.rules,
            drawn.keywords === 1 ? 'line-clamp-1' : 'line-clamp-2',
            'leading-tight',
          )}
        >
          {keywords}
        </span>
      ) : null}{' '}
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
            turned && height < LOWEST_FACE_PX && 'absolute right-0 bottom-0',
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
