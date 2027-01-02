import { XIcon } from 'lucide-react'
import { useStore } from 'zustand'
import { Button } from '@/components/ui/button'
import { useGame, usePlay } from '@/features/game/gameContext'
import { teamIsOut } from '../selectors'
import { answerNotice, noticeAnswered, watchedNotices } from './watchedStore'
import { mayLook, whoWatches } from './watcherWords'

/**
 * The first time somebody who may see this player's hand watches a game: who it is, and "Hide my hand" in one press. It
 * stands on the free part of the dock's head line, beside the hand, until it is answered or closed, and gives way to
 * what comes and goes there by itself, on a phone to the question and to the reason of a
 * pass too, and on its side to the question and to what the stack does. Nobody else at the table sees it or what became of it.
 */
export function WatchedNotice() {
  const { game, session } = useGame()
  const answered = useStore(watchedNotices, (state) => noticeAnswered(game, state.games))
  const who = usePlay((state) => whoWatches(mayLook(state.watchers)))
  const quiet = usePlay(
    (state) =>
      state.handHidden || state.phase === 'over' || state.view?.spectator === true || teamIsOut(state),
  )
  if (answered || quiet || who === '') return null
  return (
    <div
      role="group"
      aria-label={`${who} can see your hand`}
      data-slot="watched-notice"
      className="[@media(max-height:30rem)]:in-[[data-slot=dock-body]:has([data-slot=decision-dock]:not(:empty))]:hidden me-auto flex min-w-0 flex-[1_1_0] items-center gap-1.5 [@media(max-height:30rem)]:gap-0.5 [@media(max-height:30rem)]:tracking-tight text-xs leading-4 in-[[data-slot=dock-upper]:has(:is([data-slot=take-back-slot],[data-slot=go-back-slot],[data-slot=yield-slot],[data-slot=bar-lead-slot]):not(:empty))]:hidden in-[[data-slot=dock-upper]:has(:is([data-slot=passing-note],[data-slot=stack-note]))]:hidden"
    >
      <p role="status" className="min-w-0 flex-1 font-medium">
        <span className="block truncate" title={who}>
          {who}
        </span>
        <span className="block truncate">can see your hand</span>
      </p>
      <Button
        size="xs"
        variant="row"
        className="pointer-coarse:min-h-11"
        aria-label="Hide my hand from spectators"
        title="They see card backs from now on. The eye above turns it back"
        onClick={() => {
          answerNotice(game)
          session.hideHand(true)
        }}
      >
        Hide
      </Button>
      <Button
        size="xs"
        variant="ghost"
        className="px-1 pointer-coarse:min-h-11 pointer-coarse:min-w-11"
        aria-label="Close, spectators may see my hand"
        title="Close: the eye above keeps the switch"
        onClick={() => answerNotice(game)}
      >
        <XIcon aria-hidden="true" />
      </Button>
    </div>
  )
}
