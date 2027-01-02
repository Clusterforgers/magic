import { useContext } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { MulliganStatus } from '@/protocol/generated'
import { useSeatNamer, useViewerSeat } from './names'
import { TeamConsult } from './TeamConsult'
import { consultable, declaresAfter } from './consult'
import { teamLabel } from '@/lib/teams'
import { OverlayPlaceContext, useOpeningInOverlay } from './prompt/choiceOverlay'
import { HomeSlotsContext } from './prompt/useDecisionHome'
import { describeOpening, openingLine } from './turnText'

/** How a status groups for the eye: still choosing, done, or going again. */
function kindOf(status: MulliganStatus): 'choosing' | 'done' | 'again' {
  if (status === 'Deciding' || status === 'Opening') return 'choosing'
  if (status === 'Kept' || typeof status !== 'string') return 'done'
  return 'again'
}

/**
 * During the opening hands, one line that lists every seat with what it is doing: deciding, kept (and how many
 * cards it still bottoms), taking a mulligan, and how many mulligans it has taken. It is the public part of what the
 * seat panels say, in one place, so a table of any size shows it at a glance. Nothing before or after that stage.
 * In the strip it is one line of text in the room the stack's chips leave, seats that do the same named together and
 * those that are not done first; on a phone on its side it takes two lines of the strip, so that long names stand whole.
 * The list itself is there for a screen reader.
 */
export function OpeningStatus({ floating = false }: { floating?: boolean } = {}) {
  const name = useSeatNamer()
  const stage = usePlay((state) => state.view?.stage)
  const players = usePlay((state) => state.view?.players)
  const view = usePlay((state) => state.view)
  const me = useViewerSeat()
  const phone = useContext(OverlayPlaceContext).phone
  const small = useContext(HomeSlotsContext)?.small === true
  const advise = usePlay((state) => consultable(state).length > 0) && !phone
  // The floating decision carries the list itself; the strip leaves it out while that is open.
  const carried = useOpeningInOverlay()
  if (stage !== 'Mulligan' || players === undefined || (carried && !floating)) return null
  const seats = players.map((player) => {
    const after = declaresAfter(view, player.seat)
    return {
      seat: player.seat,
      name: player.seat === me ? 'You' : name(player.seat),
      kind: after === null ? kindOf(player.mulligan) : ('waiting' as const),
      says: describeOpening(player.mulligan, player.mulligans, after === null ? null : teamLabel(after)),
    }
  })
  // Each pod says how many mulligans its player took, so the short strip leaves them out.
  const line = openingLine(
    small
      ? seats.map((seat) => ({ ...seat, says: seat.says.replace(/ · \d+ mulligans? taken$/u, '') }))
      : seats,
  )
  return (
    <section
      aria-label="Opening hand decisions"
      data-slot="opening-status"
      className={
        floating
          ? 'text-center'
          : 'flex min-w-32 flex-1 items-center gap-2 overflow-hidden text-sm [contain:inline-size]'
      }
    >
      {floating ? null : (
        <p
          aria-hidden="true"
          data-slot="opening-line"
          title={line}
          className={cn(
            'min-w-0 flex-1',
            small
              ? 'line-clamp-2 text-xs leading-[0.85rem] whitespace-pre-wrap [overflow-wrap:anywhere]'
              : 'truncate whitespace-pre',
          )}
        >
          {line}
        </p>
      )}
      <ul className={floating ? 'flex flex-wrap justify-center gap-x-5 gap-y-1 text-sm' : 'sr-only'}>
        {seats.map((seat) => (
          <li
            key={seat.seat}
            data-seat-status={seat.seat}
            data-status={seat.kind}
            className="min-w-0 [overflow-wrap:anywhere]"
          >
            <span className="font-medium">{seat.name}:</span>{' '}
            <span className={cn(seat.kind === 'choosing' ? 'text-foreground' : 'text-muted-foreground')}>
              {seat.says}
            </span>
          </li>
        ))}
        {advise && floating ? (
          <li className="shrink-0">
            <TeamConsult hung={false} />
          </li>
        ) : null}
      </ul>
      {advise && !floating ? <TeamConsult hung={false} /> : null}
    </section>
  )
}
