import { memo, useEffect } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { useGame, usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { TakeBackNotice } from '@/play/store'
import { useDockForm } from './dockLayout'
import { useSeatNamer } from './names'
import {
  outcomeWords,
  REFUSAL_WORDS,
  secondsLeft,
  TAKE_BACK_NOTICE_MS,
  takeBackAction,
  takeBackLabel,
} from './takeBackText'
import { useNow } from './useNow'
import type { SeatNamer } from './names'

const noticeText = (notice: TakeBackNotice, seat: SeatNamer): string =>
  'refused' in notice ? REFUSAL_WORDS[notice.refused] : outcomeWords(notice.offer, notice.outcome, seat)

/**
 * Take-backs at the table: "Take back casting Shock" while the seat has something to take back; while a request is
 * open, Allow and Decline with the time left for a seat the table waits on, and "Waiting for the table…" for the
 * others; then a short notice of how it ended or why it was refused, which goes by itself.
 */
export const TakeBackControls = memo(function TakeBackControls() {
  const { session } = useGame()
  const seat = useSeatNamer()
  const { offer, request, notice, me, online, playing } = usePlay(
    useShallow((state) => ({
      offer: state.takeBackOffer,
      request: state.takeBackRequest,
      notice: state.takeBackNotice,
      me: state.seat,
      online: state.status === 'open',
      playing: state.phase === 'playing',
    })),
  )
  const now = useNow(request !== null)
  // A phone's line holds a request alone: it stays one line there, its sentence cut short.
  const compact = useDockForm() === 'compact'
  useEffect(() => {
    if (notice === null) return
    const timer = window.setTimeout(() => session.dismissTakeBackNotice(), TAKE_BACK_NOTICE_MS)
    return () => window.clearTimeout(timer)
  }, [notice, session])

  const noticeLine = notice !== null && (
    <div data-slot="take-back-notice" className="flex items-center gap-2 text-sm text-muted-foreground">
      <p role="status" aria-live="polite">
        {noticeText(notice, seat)}
      </p>
      <Button size="sm" variant="ghost" onClick={() => session.dismissTakeBackNotice()}>
        OK
      </Button>
    </div>
  )

  if (request !== null) {
    const action = takeBackAction(request.offer.kind, request.offer.name)
    const left = `${secondsLeft(request, now)} s${compact ? '' : ' left'}`
    const asked = me !== null && request.waiting.includes(me)
    return (
      <div data-slot="take-back" className="flex max-w-full min-w-0 flex-col items-end gap-1 text-sm">
        {noticeLine}
        {asked ? (
          <div
            role="group"
            data-request
            aria-label="Take-back request"
            className={cn(
              'flex max-w-full min-w-0 items-center justify-end gap-2',
              compact ? 'flex-nowrap' : 'flex-wrap',
            )}
          >
            <p
              className={compact ? 'min-w-0 truncate' : undefined}
              title={`${seat(request.offer.player)} wants to take back ${action}`}
            >
              {seat(request.offer.player)} wants to take back {action}
            </p>
            <span
              data-slot="take-back-clock"
              className="shrink-0 whitespace-nowrap text-muted-foreground tabular-nums"
            >
              {left}
            </span>
            <Button size="sm" disabled={!online} onClick={() => session.voteTakeBack(true)}>
              Allow
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={!online}
              onClick={() => session.voteTakeBack(false)}
            >
              Decline
            </Button>
          </div>
        ) : (
          <p
            data-slot="take-back-waiting"
            className={cn('max-w-full text-muted-foreground', compact && 'truncate')}
          >
            {me === request.offer.player
              ? `Taking back ${action}. Waiting for the table…`
              : `${seat(request.offer.player)} wants to take back ${action}. Waiting for the table…`}{' '}
            <span className="tabular-nums">{left}</span>
          </p>
        )}
      </div>
    )
  }

  const canAsk = offer !== null && playing && offer.player === me
  if (!canAsk && noticeLine === false) return null
  return (
    <div data-slot="take-back" className="flex max-w-full min-w-0 flex-col items-end gap-1">
      {noticeLine}
      {canAsk && (
        <Button
          size="sm"
          variant="outline"
          className="max-w-full max-sm:h-9 max-sm:px-3"
          title={`Take back ${takeBackAction(offer.kind, offer.name)}`}
          disabled={!online}
          onClick={() => session.takeBack()}
        >
          <span className="min-w-0 truncate">Take back {takeBackLabel(offer.kind, offer.name)}</span>
        </Button>
      )}
    </div>
  )
})
