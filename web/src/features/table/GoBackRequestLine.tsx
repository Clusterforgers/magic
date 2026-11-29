import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { useGame } from '@/features/game/gameContext'
import type { GoBackRequest } from '@/play/store'
import { useDockForm } from './dockLayout'
import { goBackAsk, goBackLabel, waitingFor } from './goBackText'
import { useSeatNamer } from './names'
import { secondsLeft } from './takeBackText'
import { useNow } from './useNow'

/** The open request: Allow and Decline for a seat asked, Cancel for the asker, who is waited on for everyone else. */
export function GoBackRequestLine({
  request,
  me,
  online,
}: {
  request: GoBackRequest
  me: number | null
  online: boolean
}) {
  const { session } = useGame()
  const seat = useSeatNamer()
  const now = useNow(true)
  // A phone's bar has one line for it: the question and the clock say the least there.
  const compact = useDockForm() === 'compact'
  const left = `${secondsLeft(request, now)} s${compact ? '' : ' left'}`
  const clock = (
    <span data-slot="go-back-clock" className="shrink-0 whitespace-nowrap text-muted-foreground tabular-nums">
      {left}
    </span>
  )
  const ask = goBackAsk(request.offer, seat)
  if (me !== null && request.waiting.includes(me)) {
    return (
      <div
        role="group"
        aria-label="Go-back request"
        data-request
        className={cn(
          'flex max-w-full min-w-0 items-center justify-end gap-x-2 gap-y-1 text-sm',
          compact ? 'flex-nowrap' : 'flex-wrap',
        )}
      >
        <p title={ask} className={compact ? 'min-w-0 truncate' : 'basis-full text-right'}>
          {compact ? `${seat(request.offer.player)}: ${goBackLabel(request.offer.step)}?` : ask}
        </p>
        {clock}
        <Button size="sm" disabled={!online} onClick={() => session.voteGoBack(true)}>
          Allow
        </Button>
        <Button size="sm" variant="outline" disabled={!online} onClick={() => session.voteGoBack(false)}>
          Decline
        </Button>
      </div>
    )
  }
  const waiting = waitingFor(request.waiting, seat)
  if (me === request.offer.player) {
    return (
      <div
        data-slot="go-back-waiting"
        data-request
        className={cn(
          'flex max-w-full min-w-0 items-center justify-end gap-x-2 gap-y-1 text-sm',
          compact ? 'flex-nowrap' : 'flex-wrap',
        )}
      >
        <p
          className={cn('text-muted-foreground', compact ? 'min-w-0 truncate' : 'basis-full text-right')}
          title={ask}
        >
          {waiting}
        </p>
        {clock}
        <Button size="sm" variant="outline" disabled={!online} onClick={() => session.cancelGoBack()}>
          Cancel
        </Button>
      </div>
    )
  }
  return (
    <p
      data-slot="go-back-waiting"
      data-request
      className={cn('text-sm text-muted-foreground', compact && 'truncate')}
    >
      {ask}. {waiting} {clock}
    </p>
  )
}
