/** A seat of the result page shown by its commander's art crop in the seat's colour, as at the table. */
import { useShallow } from 'zustand/react/shallow'
import { CommanderPortrait } from '@/features/table/CommanderPortrait'
import { SeatDot, seatHueStyle } from '@/features/table/PodParts'
import { commandCardsOf } from '@/features/table/selectors'
import type { PlayerId } from '@/protocol/generated'
import { usePlay } from './gameContext'

/** The seat's commander portrait, or its dot where there is none or it does not load. Decoration: the row names the seat. */
export function SeatFace({ seat }: { seat: PlayerId }) {
  const commanders = usePlay(useShallow((state) => commandCardsOf(state, seat)))
  return (
    <span
      aria-hidden="true"
      data-slot="seat-face"
      // The box keeps its size and the picture on a phone is less, so it stands clear of the line under the name.
      style={seatHueStyle(seat)}
      className="flex size-8 shrink-0 items-center justify-center"
    >
      <CommanderPortrait ids={commanders} className="size-6 sm:size-8" fallback={<SeatDot seat={seat} />} />
    </span>
  )
}
