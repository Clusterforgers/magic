/** How a card says which of its clauses the game leaves to the table: the list of them and the mark on the face. */
import { Hand } from 'lucide-react'
import type { MouseEvent } from 'react'
import { BY_HAND_TITLE, PARTLY_BY_HAND } from '@/lib/byHand'
import { cn } from '@/lib/utils'
import type { ManualClause, ObjectView } from '@/protocol/generated'
import { clausesOf, showClauses } from './clauses'
import { useMenuStore } from './menuStore'

/** The clauses and the reason the game leaves each to the table. */
export function ByHandList({
  clauses,
  className,
  id,
}: {
  clauses: readonly ManualClause[]
  className?: string
  id?: string
}) {
  return (
    <ul id={id} className={cn('grid gap-1', className)}>
      {clauses.map((clause) => (
        <li key={clause.text}>
          <q>{clause.text}</q> <span className="text-muted-foreground">{clause.reason}</span>
        </li>
      ))}
    </ul>
  )
}

/**
 * Where a mark sits: over the picture, at the head of its corner; as a chip in a stack row; in the bottom left
 * corner of a text face (the icon alone), whose middle stays the card's own to press; or on the name line of a card
 * that another one covers (`HeadMarks`).
 */
export type ByHandSpot = 'corner' | 'chip' | 'foot' | 'head'

interface ByHandMarkProps {
  object: ObjectView
  spot: ByHandSpot
  /** The icon alone: a small face has no room for the words. */
  compact: boolean
  /** A card on its side: the mark is as low as its other marks, clear of the row over it. */
  low?: boolean
  /** The text size of the face (`SIZE[size].text`). */
  text: string
}

/**
 * The mark of a card with clauses left to the table. A press on it (a mouse or a finger) opens the list, and the
 * focused card opens the same list with the `h` key (`useManualMenu`), so the mark itself is not in the tab order: the
 * card is the one stop and says so in its spoken name. Outside a table it only shows, with the clauses as its tooltip.
 */
export function ByHandMark({ object, spot, compact, low = false, text }: ByHandMarkProps) {
  const store = useMenuStore()
  const clauses = clausesOf(object)
  if (clauses.length === 0) return null
  const partial = object.partial === true
  const partlyTitle = `${PARTLY_BY_HAND.charAt(0).toUpperCase()}${PARTLY_BY_HAND.slice(1)}`
  const open = (event: MouseEvent<HTMLElement>): void => {
    if (store === null) return
    // The press is the mark's, not the card's: it neither pins the preview nor answers a prompt.
    event.stopPropagation()
    event.preventDefault()
    const mark = event.currentTarget
    showClauses(store, object.id, mark, mark.closest<HTMLElement>('[data-object-id]') ?? mark)
  }
  return (
    <span
      data-slot="card-support"
      data-spot={spot}
      title={`${partial ? partlyTitle : BY_HAND_TITLE}: ${clauses.map((clause) => `${clause.text} (${clause.reason})`).join('; ')}`}
      aria-hidden="true"
      onClick={store === null ? undefined : open}
      // A finger on the mark is not the long press of the card's menu.
      onPointerDown={store === null ? undefined : (event) => event.stopPropagation()}
      className={cn(
        'inline-flex items-center justify-center gap-1 rounded-full font-semibold whitespace-nowrap text-background shadow-sm',
        partial ? 'bg-support-partial' : 'bg-support-manual',
        // A text face is the fallback of a picture: its smallest size has no room for the full 24 px.
        spot === 'head' && 'pointer-events-auto',
        spot === 'head' || low
          ? 'h-4 min-w-4'
          : spot === 'corner' || !compact
            ? 'h-6 min-w-6'
            : 'h-5 min-w-5',
        spot === 'corner' && 'pointer-events-auto border border-background px-1',
        spot === 'chip' && 'px-2',
        // Above the mana strip of a land, which lies in the same corner.
        spot === 'foot' &&
          'absolute bottom-0.5 left-0.5 z-10 border border-background group-has-[[data-slot=mana-strip]]/card:bottom-5',
        store === null ? null : 'cursor-pointer hover:brightness-110',
        text,
      )}
    >
      <Hand aria-hidden="true" className="size-3 shrink-0" />
      {compact || spot === 'foot' || spot === 'head' ? null : <span>{partial ? 'Partial' : 'By hand'}</span>}
    </span>
  )
}
