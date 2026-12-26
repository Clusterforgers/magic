/** The opening hand drawn large in the prompt while its keep or mulligan is decided, as Arena shows it. */
import { anchor } from '@/features/learn/anchors'
import { useRef } from 'react'
import type { CSSProperties } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { PlayState } from '@/play/store'
import type { ObjectId } from '@/protocol/generated'
import { CardFace } from '../CardFace'
import { useSeatNamer } from '../names'
import { usePreviewHandlers } from '../usePreviewHandlers'
import { useRoving } from '../useRoving'
import { useWheelSideways } from '../useWheelSideways'

const NONE: readonly ObjectId[] = []

/** The viewer's hand in order, or none for a viewer without a seat or a hand it cannot see; wrap in `useShallow`. */
export function openingHandIds(state: PlayState): readonly ObjectId[] {
  if (state.seat === null) return NONE
  return state.view?.players.find((player) => player.seat === state.seat)?.hand.cards ?? NONE
}

function OpeningCard({ id }: { id: ObjectId }) {
  const object = usePlay((state) => state.objectsById[id])
  const handlers = usePreviewHandlers(id)
  if (object === undefined) return null
  return (
    <li
      data-slot="opening-card"
      data-opening-card={id}
      className="grid h-(--card-h) w-(--card-w) shrink-0 place-items-center"
      {...handlers}
    >
      <CardFace object={object} role={null} size="normal" fit />
    </li>
  )
}

/** The attribute with the card's id on a card of the floating panel. */
const OPENING_CARD = 'data-opening-card'

/** A card of the floating panel, the hand's one copy: the keyboard reaches it, and R or a press reads it. */
function LargeCard({ id, tabbable }: { id: ObjectId; tabbable: boolean }) {
  const object = usePlay((state) => state.objectsById[id])
  const handlers = usePreviewHandlers(id)
  if (object === undefined) return null
  return (
    <li data-slot="opening-card" className="shrink-0">
      <button
        type="button"
        data-opening-card={id}
        aria-label={`Read ${object.name}`}
        tabIndex={tabbable ? 0 : -1}
        className="grid h-(--card-h) w-(--card-w) place-items-center rounded-md text-left"
        {...handlers}
      >
        <CardFace object={object} role={null} size="normal" fit />
      </button>
    </li>
  )
}

/** The row of the floating panel: one tab stop that the arrows move along, at the width the room gives (`openingCardPx`). */
function LargeRow({
  ids,
  card,
  label,
  coach,
}: {
  ids: readonly ObjectId[]
  card: number
  label: string | undefined
  coach: ReturnType<typeof anchor>
}) {
  const { current, ...roving } = useRoving(ids, false, OPENING_CARD)
  return (
    <ul
      role="list"
      aria-label={label}
      data-slot="opening-hand"
      {...coach}
      data-large=""
      style={{ '--card-w': `${card}px`, '--card-h': `${Math.round((card * 7) / 5)}px` } as CSSProperties}
      className="flex basis-full justify-center gap-2"
      {...roving}
    >
      {ids.map((id) => (
        <LargeCard key={id} id={id} tabbable={id === current} />
      ))}
    </ul>
  )
}

/**
 * The cards of the hand being judged, whole and side by side up to 7 rem wide, so the keep is decided on the
 * cards, not on their names in the dock: seven fill the row, never below 3 rem, and a row wider than the band scrolls (a phone) rather than wrap under the answers. In the band the hand dock holds the same cards for a screen
 * reader and the keyboard, so that row is `aria-hidden` apart from its preview on hover; the floating panel's row is
 * the one copy drawn (the dock hides its own), so a screen reader reads it as the hand.
 */
export function OpeningHand({ card }: { card?: number } = {}) {
  const coach = anchor('opening.hand')
  const ids = usePlay(useShallow(openingHandIds))
  const seat = usePlay((state) => state.seat)
  const name = useSeatNamer()
  if (ids.length === 0) return null
  if (card !== undefined)
    return (
      <LargeRow
        ids={ids}
        card={card}
        label={seat === null ? undefined : `${name(seat)}'s hand`}
        coach={coach}
      />
    )
  return <OpeningRow ids={ids} coach={coach} />
}

/** The opening hand in the band: one row that scrolls where it is wider than the band, a wheel moving it sideways. */
function OpeningRow({ ids, coach }: { ids: readonly ObjectId[]; coach: ReturnType<typeof anchor> }) {
  const row = useRef<HTMLUListElement>(null)
  useWheelSideways(row)
  return (
    <ul
      ref={row}
      aria-hidden="true"
      data-slot="opening-hand"
      {...coach}
      className="flex basis-full justify-center-safe gap-2 overflow-x-auto [container-type:inline-size] [--card-h:calc(var(--card-w)*7/5)] [--card-w:max(3rem,min(7rem,11dvh,calc((100cqw_-_3rem)/7)))]"
    >
      {ids.map((id) => (
        <OpeningCard key={id} id={id} />
      ))}
    </ul>
  )
}
