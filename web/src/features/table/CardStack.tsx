import { memo } from 'react'
import type { ReactNode } from 'react'
import { ManaStrip } from './ManaStrip'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { cardLabel, MARK_WORDS } from './cardModel'
import { FOCUS_RING, HIGHLIGHT, SIZE } from './cardSize'
import type { CardSize } from './cardSize'
import { CardFace } from './CardFace'
import { ChosenMark } from './ChosenMark'
import { useDrawnWidth } from './ImageFace'
import { useCardMark, useMarksStore } from './prompt/marks'
import { combatRoleIn } from './selectors'
import { useNews } from './useLinks'
import { usePreviewHandlers } from './usePreviewHandlers'

/** A card this wide (px) has room for the count of its pile in larger figures. */
const BIG_COUNT_PX = 56

/** A lying face is as low as its name and one line of signs, so what hangs on its foot hangs under those. */
const LYING_FOOT = '-bottom-2'

/** Where the mana mark of a pile stands, clear of a count of one figure and of two. */
const STRIP_LEFT = { small: ['left-7', 'left-9'], big: ['left-8', 'left-10'] } as const

/**
 * A box laid over the face of a card, for the marks that hang on its foot: as high as the face is drawn, so a mark of a
 * tapped card stands on the lying face and not at the foot of the upright box around it. Its container places it where
 * it places the face.
 */
export function FaceFoot({
  tapped,
  className,
  children,
}: {
  tapped: boolean
  className?: string
  children: ReactNode
}) {
  return (
    <span
      data-slot="face-foot"
      className={cn(
        'pointer-events-none absolute w-(--card-w)',
        // A lying face stands at the top of its box, whatever draws it.
        tapped ? 'h-[calc(var(--card-w)*5/7)] self-start' : 'h-(--card-h)',
        className,
      )}
    >
      {children}
    </span>
  )
}

/** The "×N" chip of a stack, at the foot of its first card, where the face has the least to say; `big` where it has room. */
export function StackCount({
  count,
  big = false,
  className,
}: {
  count: number
  big?: boolean
  className?: string
}) {
  return (
    <span
      aria-hidden="true"
      data-slot="stack-count"
      className={cn(
        'absolute -bottom-1 -left-1 rounded-full bg-foreground px-1.5 text-background tabular-nums',
        big ? 'text-sm leading-5 font-bold' : 'text-xs leading-4 font-semibold',
        className,
      )}
    >
      ×{count}
    </span>
  )
}

/** The edges of a pile the prompt takes whole, in the colour of its mark, so the mark is not lost behind them. */
const PILE_MARK = {
  legal:
    'shadow-[2px_2px_0_3px_var(--background),3px_3px_0_3px_var(--primary),0_0_12px_color-mix(in_oklch,var(--primary)_55%,transparent)]',
  selected: 'shadow-[2px_2px_0_4px_var(--background),3px_3px_0_4px_var(--selected)]',
}

/** Props of a closed stack. */
export interface CardStackProps {
  /** The permanent drawn on top of the pile: the stack's first member. */
  id: ObjectId
  /** How many equal permanents the pile holds. */
  count: number
  /** All of them, the one on top first. */
  members: readonly ObjectId[]
  size?: CardSize
  /** The box comes from the row the stack sits in, as for a `Card`. */
  fit?: boolean
  /** False takes the stack out of the tab order; a row keeps exactly one of its cards tabbable. */
  tabbable?: boolean
  /** Opens the stack in place, given the card on top; called by a click and by Enter or Space. */
  onOpen: (id: ObjectId) => void
  /** Another card lies over all but the name line, where the row writes the count (`HeadMarks`). */
  covered?: boolean
}

/**
 * Equal permanents drawn as one card with a "×N" chip and two edges behind it. A click or Enter opens it in place
 * (`onOpen`); hover and focus preview the card on top. While a prompt takes equal cards as piles (`Piles`), a click or
 * Enter chooses the whole pile instead. It reads only the object of the card on top, and is memoised.
 */
export const CardStack = memo(function CardStack({
  id,
  count,
  members,
  size = 'normal',
  fit = false,
  tabbable = true,
  onOpen,
  covered = false,
}: CardStackProps) {
  const object = usePlay((state) => state.objectsById[id])
  // A stack with a member the prompt needs is open unless the prompt takes it whole, as a pile.
  const { highlight, toggles, note } = useCardMark(id)
  const marks = useMarksStore()
  const drawnWidth = useDrawnWidth(size, fit)
  const big = drawnWidth >= BIG_COUNT_PX
  const role = usePlay((state) => combatRoleIn(state, id))
  const news = useNews(members)
  const chosen = highlight === 'selected'
  const picks = chosen || highlight === 'legal'
  // A click opens the stack and pins nothing: it is an act, not a request to look.
  const handlers = usePreviewHandlers(id, (from) => (picks ? marks.select(id, from, members) : onOpen(id)))
  if (object === undefined) return null
  const words = [
    ...(picks && !(chosen && toggles) ? [MARK_WORDS[highlight]] : []),
    ...(note === undefined || note.words === '' ? [] : [note.words]),
  ]
    .map((word) => `, ${word}`)
    .join('')
  const tapped = object.permanent?.tapped === true
  return (
    <button
      type="button"
      data-object-id={id}
      data-stack={count}
      data-pile={members.join(' ')}
      data-cue={note?.cue}
      data-highlight={highlight}
      data-news={news?.what}
      data-in-combat={role === null ? undefined : true}
      data-size={size}
      data-tapped={tapped || undefined}
      aria-label={`${count} × ${cardLabel(object, role, news === undefined ? {} : { news })}, stacked${words}`}
      aria-expanded={picks ? undefined : false}
      aria-pressed={picks && toggles ? chosen : undefined}
      tabIndex={tabbable ? 0 : -1}
      {...handlers}
      className={cn(
        'relative grid h-(--card-h) w-(--card-w) shrink-0 place-items-center rounded-md outline-offset-3',
        FOCUS_RING,
        fit ? null : SIZE[size].vars,
        highlight === undefined ? null : HIGHLIGHT[highlight],
        chosen ? PILE_MARK.selected : picks ? PILE_MARK.legal : null,
      )}
    >
      <CardFace
        object={object}
        role={role}
        size={size}
        fit={fit}
        note={note}
        stacked={!picks}
        links={news === undefined ? undefined : { news }}
      />
      {covered ? null : (
        <FaceFoot tapped={tapped}>
          <StackCount
            count={count}
            big={big}
            className={cn(tapped && LYING_FOOT, picks && 'bg-primary font-bold text-primary-foreground')}
          />
          {/* What one of them gives, beside how many there are. */}
          <ManaStrip
            id={id}
            className={cn(tapped && LYING_FOOT, STRIP_LEFT[big ? 'big' : 'small'][count > 9 ? 1 : 0])}
          />
        </FaceFoot>
      )}
      {chosen ? <ChosenMark /> : null}
    </button>
  )
})
