import { memo, useEffect } from 'react'
import { Undo2 } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { whenIdle } from '@/features/cards/prefetch'
import { useGame, usePlay } from '@/features/game/gameContext'
import { useDockForm } from './dockLayout'
import { GO_BACK_KEY, GO_BACK_REFUSAL_WORDS, goBackLabel, goBackOutcomeWords } from './goBackText'
import { lazyPart } from './lazyPart'
import { KeyHint } from './prompt/KeyHint'
import { isFocusFree } from './prompt/usePrimaryKey'
import { useSeatNamer } from './names'
import { TAKE_BACK_NOTICE_MS } from './takeBackText'

// Only games with more than one person in them ask a go-back of others: the request's line loads after the table.
const REQUEST = lazyPart(() => import('./GoBackRequestLine').then((module) => module.GoBackRequestLine))

/**
 * Going back a step at the table: "Back to main phase" while the server offers the seat an earlier step it passed
 * in (Backspace too, while nothing has the keyboard); while a request over other people's passes is open, Allow and
 * Decline for a seat asked, "Waiting for Bo…" with Cancel for the asker; then a short line saying how it ended or why a
 * go-back was refused, which goes by itself.
 */
export const GoBackControl = memo(function GoBackControl() {
  const { session } = useGame()
  const { offer, refused, request, notice, me, online, playing, takeBack } = usePlay(
    useShallow((state) => ({
      offer: state.goBackOffer,
      refused: state.goBackRefused,
      request: state.goBackRequest,
      notice: state.goBackNotice,
      me: state.seat,
      online: state.status === 'open',
      playing: state.phase === 'playing',
      takeBack: state.takeBackOffer !== null,
    })),
  )
  const seat = useSeatNamer()
  const form = useDockForm()
  const canGo = offer !== null && playing && online && offer.player === me && request === null
  // The dock's head is one line, with the Stops button at its end: beside a take-back the button is its icon.
  const iconOnly = takeBack

  // Loaded while the table is idle, so a request that comes later shows its buttons at once.
  useEffect(() => whenIdle(() => void REQUEST.load().catch(() => undefined)), [])

  useEffect(() => {
    if (refused === null) return
    const timer = window.setTimeout(() => session.dismissGoBackRefusal(), TAKE_BACK_NOTICE_MS)
    return () => window.clearTimeout(timer)
  }, [refused, session])

  useEffect(() => {
    if (notice === null) return
    const timer = window.setTimeout(() => session.dismissGoBackNotice(), TAKE_BACK_NOTICE_MS)
    return () => window.clearTimeout(timer)
  }, [notice, session])

  useEffect(() => {
    if (!canGo) return
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== GO_BACK_KEY || event.repeat || event.altKey || event.ctrlKey || event.metaKey) return
      if (event.shiftKey || event.defaultPrevented || !isFocusFree(event.target)) return
      event.preventDefault()
      session.goBack()
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [canGo, session])

  const line =
    refused !== null
      ? GO_BACK_REFUSAL_WORDS[refused]
      : notice !== null
        ? goBackOutcomeWords(notice.offer, notice.outcome, seat)
        : null
  const open = request !== null && playing
  if (!canGo && line === null && !open) return null
  return (
    <div data-slot="go-back" className="flex max-w-full min-w-0 flex-col items-end gap-1">
      {line !== null && (
        <div data-slot="go-back-notice" className="flex items-center gap-2 text-sm text-muted-foreground">
          <p role="status" aria-live="polite">
            {line}
          </p>
          <Button
            size="sm"
            variant="ghost"
            onClick={() =>
              refused !== null ? session.dismissGoBackRefusal() : session.dismissGoBackNotice()
            }
          >
            OK
          </Button>
        </div>
      )}
      {open && <REQUEST.Part request={request} me={me} online={online} />}
      {canGo && (
        <Button
          size="sm"
          variant="outline"
          className="max-w-full max-sm:h-9 max-sm:px-3"
          aria-keyshortcuts={GO_BACK_KEY}
          aria-label={iconOnly ? goBackLabel(offer.step) : undefined}
          title={`${goBackLabel(offer.step)} (${GO_BACK_KEY})`}
          onClick={() => session.goBack()}
        >
          <Undo2 aria-hidden className="size-4 shrink-0" />
          {iconOnly ? null : <span className="min-w-0 truncate">{goBackLabel(offer.step)}</span>}
          {form === 'full' && !iconOnly ? <KeyHint>⌫</KeyHint> : null}
        </Button>
      )}
    </div>
  )
})
