import type { PlayState } from '@/play/store'
import type { PlayerId } from '@/protocol/generated'
import { cn } from '@/lib/utils'
import { LifeFx } from './fx/LifeFx'

/** Whether `seat` has left the game for good. */
export const isOut = (state: PlayState, seat: PlayerId): boolean =>
  (state.view?.players.find((player) => player.seat === seat)?.lost ?? null) !== null

/** The word in the place of the life total of a seat that is out of the game, so no figure says it still plays. */
export function SeatOut({ as, seat, className }: { as: 'p' | 'span'; seat: PlayerId; className: string }) {
  // The life's own box, so the last hit is shown on it as every other.
  return (
    <LifeFx
      as={as}
      seat={seat}
      className={cn('shrink-0 font-display leading-none text-destructive', className)}
    >
      <span data-slot="seat-out">Out</span>
    </LifeFx>
  )
}
